# whole-file feature:two_factor
"""Two-factor sign-in, through the real routes: every way of signing in being
asked for a code, the code and the challenge working only once, the lockout,
and what turning it on, off or resetting it ends. Go's twin is
server/routes/two_factor_test.go."""
from __future__ import annotations

import asyncio
import json

from app.core import db , encryption
from app.models import credentials , login_tokens , two_factor , users
from app.tests.test_passwords import AuthRoutesTestCase , TestClient , code_for , login_rules


class TwoFactorTest( AuthRoutesTestCase ):
    def test_rfc_6238_vector( self ) -> None:
        # Appendix B of the RFC, seed "12345678901234567890", t = 59. The RFC
        # shows eight digits, 94287082; six is the same value's tail.
        self.assertEqual( encryption.totp_code( "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" , 59 // 30 ) , "287082" )

    def test_the_secret_is_encrypted_on_its_own( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        secret , _ = self.enrol( alice )
        # This store has encrypt_at_rest off, so the record is plain JSON.
        record = self.store.get( db.BUCKET_USERS , self.alice.id )
        self.assertNotIn( secret , str( record ) )
        self.assertEqual( encryption.xchacha_decrypt_string( encryption.subkey( self.store.root , encryption.PURPOSE_TOTP ) , record[ "totp_secret" ] ) , secret )

    def test_a_login_link_asks_for_the_code( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        secret , _ = self.enrol( alice )
        fresh = self.new_client()
        credential = login_tokens.issue_login_token( self.store , self.alice.id , 600 )
        response = fresh.post( "/api/login" , json={ "credential": credential } ).json()
        self.assertTrue( response[ "two_factor" ] )
        self.assertEqual( fresh.get( "/api/me" ).status_code , 401 )

        wrong = fresh.post( "/api/login/two-factor" , json={ "challenge": response[ "challenge" ] , "code": "000000" } )
        self.assertEqual( wrong.json() , { "error": "two_factor_wrong" , "code": "forbidden" } )
        right = fresh.post( "/api/login/two-factor" , json={ "challenge": response[ "challenge" ] , "code": code_for( secret , 1 ) } )
        self.assertEqual( right.status_code , 200 )
        self.assertEqual( fresh.get( "/api/me" ).json()[ "id" ] , self.alice.id )

    # >>> feature:passwords
    def test_a_password_asks_for_the_code( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        self.set_password( alice , "alice" , "correct horse" )
        secret , _ = self.enrol( alice )
        fresh = self.new_client()
        response = self.login( fresh , "alice" , "correct horse" ).json()
        self.assertTrue( response[ "two_factor" ] )
        self.assertEqual( fresh.get( "/api/me" ).status_code , 401 )
        fresh.post( "/api/login/two-factor" , json={ "challenge": response[ "challenge" ] , "code": code_for( secret , 1 ) } )
        self.assertEqual( fresh.get( "/api/me" ).status_code , 200 )

    # <<< feature:passwords
    def test_a_code_works_once( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        secret , _ = self.enrol( alice )
        code = code_for( secret , 1 )
        for expected in ( 200 , 403 ):
            challenge = login_tokens.redeem_login_token(
                self.store , login_tokens.issue_login_token( self.store , self.alice.id , 600 ) ,
                login_rules( self.cfg ) ,
            ).challenge
            response = self.new_client().post( "/api/login/two-factor" , json={ "challenge": challenge , "code": code } )
            self.assertEqual( response.status_code , expected )

    def test_a_challenge_works_once( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        _ , recovery = self.enrol( alice )
        challenge = self.new_challenge()
        self.assertEqual( self.finish( challenge , recovery[ 0 ] ).status_code , 200 )
        self.assertEqual( self.finish( challenge , recovery[ 1 ] ).json() , { "error": "challenge_invalid" , "code": "invalid" } )

    def new_challenge( self ) -> str:
        return login_tokens.redeem_login_token(
            self.store , login_tokens.issue_login_token( self.store , self.alice.id , 600 ) , login_rules( self.cfg )
        ).challenge

    def finish( self , challenge: str , code: str ) -> object:
        return self.new_client().post( "/api/login/two-factor" , json={ "challenge": challenge , "code": code } )

    def test_a_recovery_code_works_once( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        _ , recovery = self.enrol( alice )
        self.assertEqual( len( recovery ) , two_factor.RECOVERY_CODE_COUNT )
        self.assertEqual( self.finish( self.new_challenge() , recovery[ 0 ].lower() ).status_code , 200 )
        self.assertEqual( self.finish( self.new_challenge() , recovery[ 0 ] ).status_code , 403 )

    def test_wrong_codes_lock( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        secret , _ = self.enrol( alice )
        challenge = self.new_challenge()
        for _ in range( 5 ):
            self.finish( challenge , "000000" )
        self.assertEqual( self.finish( challenge , code_for( secret , 1 ) ).json() , { "error": "two_factor_locked" , "code": "rate_limited" } )

    def test_parallel_wrong_codes_cannot_pass_the_lockout( self ) -> None:
        """S4: twenty wrong codes sent at once get at most five evaluated. The
        lockout used to be checked before the code and recorded after it, so
        parallel guesses all slipped past the check."""
        alice = self.sign_in_with_link( self.alice.id )
        self.enrol( alice )
        challenge = self.new_challenge()
        body = json.dumps( { "challenge": challenge , "code": "000000" } ).encode()

        async def post() -> int:
            sent: list[ dict ] = []
            received = False

            async def receive() -> dict:
                nonlocal received
                if received:
                    await asyncio.sleep( 3600 )
                received = True
                return { "type": "http.request" , "body": body , "more_body": False }

            async def send( message: dict ) -> None:
                sent.append( message )

            scope = {
                "type": "http" , "asgi": { "version": "3.0" } , "http_version": "1.1" , "method": "POST" ,
                "scheme": "https" , "path": "/api/login/two-factor" , "raw_path": b"/api/login/two-factor" ,
                "query_string": b"" , "root_path": "" , "client": ( "127.0.0.1" , 50000 ) , "server": ( "testserver" , 443 ) ,
                "headers": [ ( b"content-type" , b"application/json" ) , ( b"host" , b"testserver" ) ] ,
            }
            await self.app( scope , receive , send )
            return sent[ 0 ][ "status" ]

        async def all_at_once() -> list[ int ]:
            return await asyncio.gather( *( post() for _ in range( 20 ) ) )

        statuses = asyncio.run( all_at_once() )
        self.assertLessEqual( statuses.count( 403 ) , 5 , statuses )

    def test_turning_it_off_needs_a_code( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        secret , _ = self.enrol( alice )
        token = self.csrf( alice )
        refused = alice.post( "/api/account/two-factor/disable" , json={ "code": "" , "csrf_token": token } )
        self.assertEqual( refused.status_code , 403 )
        done = alice.post( "/api/account/two-factor/disable" , json={ "code": code_for( secret , 1 ) , "csrf_token": token } )
        self.assertEqual( done.status_code , 200 )
        self.sign_in_with_link( self.alice.id )

    # >>> feature:passwords
    def test_changing_a_password_needs_a_code( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        secret , _ = self.enrol( alice )
        self.assertEqual( self.set_password( alice , "alice" , "correct horse" ).json() , { "error": "two_factor_wrong" , "code": "forbidden" } )
        self.assertEqual( self.set_password( alice , "alice" , "correct horse" , code_for( secret , 1 ) ).status_code , 200 )

    # <<< feature:passwords
    def test_the_toggle_stops_asking_and_restores( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        self.enrol( alice )
        self.set_config( two_factor_enabled=False )
        self.sign_in_with_link( self.alice.id )
        token = self.csrf( alice )
        self.assertEqual( alice.post( "/api/account/two-factor/start" , json={ "csrf_token": token } ).status_code , 404 )
        self.set_config( two_factor_enabled=True )
        credential = login_tokens.issue_login_token( self.store , self.alice.id , 600 )
        self.assertTrue( self.new_client().post( "/api/login" , json={ "credential": credential } ).json()[ "two_factor" ] )

    def test_disabling_the_account_ends_a_sign_in_in_progress( self ) -> None:
        alice = self.sign_in_with_link( self.alice.id )
        secret , _ = self.enrol( alice )
        challenge = self.new_challenge()
        credentials.set_user_disabled( self.store , self.alice.id , True )
        self.assertEqual( self.finish( challenge , code_for( secret , 1 ) ).json() , { "error": "challenge_invalid" , "code": "invalid" } )

    def test_turning_two_factor_on_ends_other_sessions( self ) -> None:
        """S15: an attacker's session stayed signed in after the victim
        enrolled. The session that turned it on stays."""
        attacker = self.sign_in_with_link( self.alice.id )
        victim = self.sign_in_with_link( self.alice.id )
        self.enrol( victim )
        self.assertEqual( attacker.get( "/api/me" ).status_code , 401 )
        self.assertEqual( victim.get( "/api/me" ).status_code , 200 )

    def test_resetting_two_factor_ends_every_session( self ) -> None:
        """S15: an admin resetting someone's two-factor ends every session
        that account holds."""
        alice = self.sign_in_with_link( self.alice.id )
        self.enrol( alice )
        owner = self.sign_in_with_link( self.owner.id )
        path = f"/api/admin/users/{self.alice.id}/reset-two-factor"
        self.assertEqual( owner.post( path , json={ "csrf_token": self.csrf( owner ) } ).status_code , 200 )
        self.assertEqual( alice.get( "/api/me" ).status_code , 401 )

    def test_reset_rules( self ) -> None:
        second_admin = users.create_user( self.store , "Second" , users.ROLE_ADMIN )
        admin_client = self.sign_in_with_link( second_admin.id )
        # The seat is the owner here; it has no two-factor of its own.
        owner_client = self.sign_in_with_link( self.seat.id )
        alice = self.sign_in_with_link( self.alice.id )
        self.enrol( alice )
        self.enrol( admin_client )

        def reset( client: TestClient , user_id: int ) -> int:
            path = f"/api/admin/users/{user_id}/reset-two-factor"
            return client.post( path , json={ "csrf_token": self.csrf( client ) } ).status_code

        self.assertEqual( reset( admin_client , self.seat.id ) , 403 )
        self.assertEqual( reset( admin_client , second_admin.id ) , 400 )
        self.assertEqual( reset( owner_client , self.seat.id ) , 400 )
        self.assertEqual( reset( admin_client , self.alice.id ) , 200 )
        self.assertEqual( reset( owner_client , second_admin.id ) , 200 )
        self.assertFalse( two_factor.is_on( users.get_user( self.store , self.alice.id ) ) )
        # The CLI may do what the web may not.
        self.enrol( self.sign_in_with_link( self.owner.id ) )
        self.assertTrue( credentials.reset_two_factor( self.store , self.owner.id , None ) )
        self.assertFalse( two_factor.is_on( users.get_user( self.store , self.owner.id ) ) )



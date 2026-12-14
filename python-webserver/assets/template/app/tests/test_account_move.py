"""Moving one account to another instance of this container (portal contract
capability account_move, spec INST-42..46): POST
/api/owner/instances/{iid}/users/{user_id}/move, the transfer's export piped
into its import inside the process. Go's twin is
server/routes/account_move_test.go."""
from __future__ import annotations

from dataclasses import replace
from datetime import datetime , timedelta , timezone
from typing import Any

from app.core import db , instances
from app.core import logs  # feature:logs
from app.models import user_data , users
from app.models import files  # feature:files
from app.models import portal  # feature:api_keys
from app.tests import test_files_routes  # feature:files
from app.tests.test_transfer import TRACKS , TransferCase , copy_nothing

NOBODY = "AAAAAAAAAAAA"


class MoveCase( TransferCase ):
    # >>> feature:files
    # The upload helpers of test_files_routes, without its tests.
    post = test_files_routes.FilesRoutes.post
    piece = test_files_routes.FilesRoutes.piece
    uploaded = test_files_routes.FilesRoutes.uploaded

    # <<< feature:files
    def setUp( self ) -> None:
        super().setUp()
        self.register_parts()
        target , self.target , _ = self.second_instance( "Target" )
        self.make_tables( self.target )
        self.to_iid = target.iid
        self.road = self.put_playlist( self.alice.id , "Road trip" )
        self.put_playlist( self.alice.id , "Favorites" )
        self.store.put( TRACKS , "t1" , { "id": "t1" , "user_id": self.alice.id , "playlist_id": self.road[ "id" ] , "title": "Song" } )

    def move( self , user_id: int , iid: str = "" , cookie: str = "" , key: str = "" , **body: Any ) -> tuple[ int , Any ]:
        path = f"/api/owner/instances/{iid or self.iid}/users/{user_id}/move"
        body = { "to_iid": self.to_iid , **body }
        if key:
            return self.call( "POST" , path , key=key , body=body )
        cookie = cookie or self.control_cookie
        return self.call( "POST" , path , cookie=cookie , body={ **body , "csrf_token": self.csrf( cookie ) } )

    def named( self , store: Any , name: str ) -> list[ users.User ]:
        return [ user for user in users.list_users( store ) if user.display_name == name ]

    def refused( self , reply: tuple[ int , Any ] , status: int , code: str , field: str = "" ) -> None:
        got , body = reply
        self.assertEqual( ( got , body.get( "code" ) ) , ( status , code ) , body )
        if field:
            self.assertEqual( body.get( "field" ) , field , body )

    # >>> feature:logs
    def entries( self , scope: str , message: str ) -> list[ dict ]:
        logger = self.app.state.logs.for_scope( scope )
        # The writer thread is not running in a test app: write what is queued.
        while not logger._queue.empty():
            logger._write( logger._queue.get_nowait() )
        logger.flush()
        return [ record for record in logger.read_day( logger.today() , logs.Query() )[ 0 ] if record.get( "msg" ) == message ]

    # <<< feature:logs


class Moving( MoveCase ):
    def test_a_move_makes_the_account_and_deletes_the_source( self ) -> None:
        status , reply = self.move( self.alice.id )
        self.assertEqual( status , 200 , reply )
        self.assertEqual( ( reply[ "dry_run" ] , reply[ "created" ] , reply[ "source_deleted" ] ) , ( False , True , True ) )
        [ made ] = self.named( self.target , "Alice" )
        self.assertEqual( ( reply[ "user_id" ] , made.role ) , ( made.id , users.ROLE_USER ) )
        self.assertEqual( set( self.playlists_of( made.id , self.target ) ) , { "Road trip" , "Favorites" } )
        [ track ] = [ record for _ , record in self.target.all( TRACKS ) ]
        self.assertEqual( track[ "playlist_id" ] , self.playlists_of( made.id , self.target )[ "Road trip" ][ "id" ] )
        self.assertEqual( self.part( reply , "playlists" )[ "imported" ] , 2 )
        self.assertIn( { "name": "test_notes" , "reason": "not transferable yet" } , reply[ "not_transferred" ] )
        # Gone from the source as moved (AUTH-89): the playlists went with it.
        # tracks has no left, so its record stays, as AUTH-24 leaves it.
        self.assertIsNone( users.get_user( self.store , self.alice.id ) )
        self.assertEqual( self.playlists_of( self.alice.id ) , {} )
        self.assertIsNotNone( self.store.get( TRACKS , "t1" ) )
        # >>> feature:logs
        [ moved ] = self.entries( "" , "account moved" )
        self.assertEqual(
            { name: moved[ "detail" ][ name ] for name in ( "from_iid" , "to_iid" , "from_user_id" , "to_user_id" ) } ,
            { "from_iid": self.iid , "to_iid": self.to_iid , "from_user_id": self.alice.id , "to_user_id": made.id } ,
        )
        self.assertEqual( len( self.entries( self.iid , "user data exported" ) ) , 1 )
        [ deleted ] = self.entries( self.iid , "user deleted" )
        self.assertTrue( deleted[ "detail" ][ "moved" ] )
        self.assertEqual( len( self.entries( self.to_iid , "user data imported" ) ) , 1 )
        # <<< feature:logs

    def test_a_move_into_an_existing_account_merges_and_may_keep_the_source( self ) -> None:
        there = users.create_user( self.target , "Alice too" , users.ROLE_USER )
        self.put_playlist( there.id , "Road trip" , self.target )
        before = len( users.list_users( self.target ) )
        status , reply = self.move( self.alice.id , into_user_id=there.id , keep_source=True , on_name_clash="skip" )
        self.assertEqual( status , 200 , reply )
        self.assertEqual( ( reply[ "user_id" ] , reply[ "created" ] , reply[ "source_deleted" ] ) , ( there.id , False , False ) )
        playlists = self.part( reply , "playlists" )
        self.assertEqual( ( playlists[ "imported" ] , playlists[ "skipped" ] , playlists[ "clashes" ] ) , ( 1 , 1 , [ "Road trip" ] ) )
        self.assertEqual( set( self.playlists_of( there.id , self.target ) ) , { "Road trip" , "Favorites" } )
        self.assertEqual( len( users.list_users( self.target ) ) , before )
        # The track's playlist was skipped as a clash, so it is too.
        self.assertEqual( self.part( reply , "tracks" )[ "skipped" ] , 1 )
        self.assertIsNotNone( users.get_user( self.store , self.alice.id ) )

    def test_the_new_account_keeps_its_role_and_expiry( self ) -> None:
        later = ( datetime.now( timezone.utc ) + timedelta( days=9 ) ).replace( microsecond=0 )
        pia = users.create_user( self.store , "Pia moved" , users.ROLE_ADMIN , later )
        status , reply = self.move( pia.id )
        self.assertEqual( status , 200 , reply )
        made = users.get_user( self.target , reply[ "user_id" ] )
        self.assertEqual( ( made.display_name , made.role , made.expires_at ) , ( "Pia moved" , users.ROLE_ADMIN , later ) )

    def test_a_dry_run_writes_nothing_in_either_instance( self ) -> None:
        before = ( users.list_users( self.target ) , self.target.all( db.BUCKET_USERS ) )
        status , reply = self.move( self.alice.id , dry_run=True )
        self.assertEqual( status , 200 , reply )
        self.assertEqual( ( reply[ "dry_run" ] , reply[ "user_id" ] , reply[ "created" ] , reply[ "source_deleted" ] ) , ( True , 0 , True , False ) )
        self.assertEqual( self.part( reply , "playlists" )[ "imported" ] , 2 )
        self.assertEqual( ( users.list_users( self.target ) , self.target.all( db.BUCKET_USERS ) ) , before )
        self.assertEqual( self.target.all( TRACKS ) , [] )
        self.assertIsNotNone( users.get_user( self.store , self.alice.id ) )
        self.assertEqual( self.entries( "" , "account moved" ) , [] )  # feature:logs

    def test_a_part_never_copied_moves_with_its_owner( self ) -> None:
        """AUTH-87: boards are never copied, yet the ones the account owns
        move with it; one it is only a member of stays."""
        self.register_boards()
        self.put_board( self.alice.id , "Plan" , [ self.bob.id ] )
        self.put_board( self.bob.id , "Bob's" , [ self.alice.id ] )
        status , reply = self.move( self.alice.id )
        self.assertEqual( ( status , self.part( reply , "test_boards" )[ "imported" ] ) , ( 200 , 1 ) , reply )
        self.assertNotIn( "test_boards" , [ each[ "name" ] for each in reply[ "not_transferred" ] ] )
        self.assertEqual( self.boards_of( reply[ "user_id" ] , self.target ) , [ "Plan" ] )
        self.assertEqual( self.boards_of( self.bob.id ) , [ "Bob's" ] )

    def test_a_failing_part_leaves_the_target_untouched_and_the_source_whole( self ) -> None:
        def broken( *_: Any ) -> user_data.PartReport:
            raise RuntimeError( "broken on purpose" )

        def export_one( tx: Any , user: users.User , out: Any ) -> None:
            out.write( { "id": 1 } )

        self.addCleanup( user_data.register_user_data( "broken" , copy_nothing , export=export_one , import_=broken ) )
        before = self.target.all( db.BUCKET_USERS )
        self.assertEqual( self.move( self.alice.id )[ 0 ] , 500 )
        self.assertEqual( self.target.all( db.BUCKET_USERS ) , before )
        self.assertEqual( self.target.all( TRACKS ) , [] )
        self.assertIsNotNone( users.get_user( self.store , self.alice.id ) )
        self.assertEqual( len( self.playlists_of( self.alice.id ) ) , 2 )
        self.assertEqual( list( self.target.uploads_dir.iterdir() ) if self.target.uploads_dir.is_dir() else [] , [] )  # feature:files

    # >>> feature:files
    def test_files_arrive_under_the_target_s_keys_and_open( self ) -> None:
        cookie = self.session( self.alice.id )
        content = bytes( range( 256 ) ) * 4000
        source_id = self.uploaded( cookie , "notes.txt" , content )
        source = files.get_file( self.store , source_id )
        status , reply = self.move( self.alice.id , keep_source=True )
        self.assertEqual( ( status , self.part( reply , "files" )[ "imported" ] ) , ( 200 , 1 ) , reply )
        [ moved ] = files.list_files( self.target , reply[ "user_id" ] )
        self.assertNotEqual( ( moved.id , moved.key ) , ( source.id , source.key ) )
        response = self.request( "GET" , f"/api/files/{moved.id}/download" , cookie=self.session( reply[ "user_id" ] , self.target ) )
        self.assertEqual( ( response.status_code , response.content ) , ( 200 , content ) )
        self.assertEqual( list( self.target.uploads_dir.iterdir() ) , [] )

    def test_the_target_s_storage_limit_applies( self ) -> None:
        self.uploaded( self.session( self.alice.id ) , "notes.txt" , b"x" * 4000 )
        self.manager.set_limits( self.to_iid , instances.Limits( storage_bytes=1000 ) )
        self.refused( self.move( self.alice.id ) , 413 , "instance_quota" )
        self.assertEqual( self.named( self.target , "Alice" ) , [] )
        self.assertIsNotNone( users.get_user( self.store , self.alice.id ) )

    # <<< feature:files


class Refusals( MoveCase ):
    def test_the_ladder_in_order( self ) -> None:
        # 404: an instance, then an account, before a 400.
        self.refused( self.move( self.alice.id , iid=NOBODY ) , 404 , "not_found" )
        self.refused( self.move( self.alice.id , to_iid=NOBODY ) , 404 , "not_found" )
        self.refused( self.move( 9999 , to_iid=self.iid ) , 404 , "not_found" )
        self.refused( self.move( self.alice.id , into_user_id=9999 ) , 404 , "not_found" , "into_user_id" )
        # 400.
        self.refused( self.move( self.alice.id , to_iid=self.iid ) , 400 , "invalid" , "to_iid" )
        self.refused( self.move( self.alice.id , on_name_clash="replace" ) , 400 , "invalid" , "on_name_clash" )
        # 409 owner_seat, either side.
        self.refused( self.move( self.owner.id ) , 409 , "owner_seat" )
        self.refused( self.move( self.alice.id , into_user_id=users.get_owner_id( self.target ) ) , 409 , "owner_seat" )
        self.assertIsNotNone( users.get_user( self.store , self.alice.id ) )

    def test_an_instance_that_is_not_active( self ) -> None:
        self.manager.set_offline( self.to_iid , True )
        self.refused( self.move( self.alice.id , on_name_clash="replace" ) , 400 , "invalid" , "on_name_clash" )
        self.refused( self.move( self.alice.id ) , 503 , "instance_offline" )
        self.manager.set_offline( self.to_iid , False )
        self.manager.archive( self.to_iid )
        self.refused( self.move( self.alice.id ) , 409 , "conflict" )
        # Purged, as purge_archived leaves the row once its files are gone.
        self.manager._change( self.to_iid , lambda row: replace( row , status=instances.STATUS_PURGED ) )
        self.refused( self.move( self.alice.id ) , 410 , "instance_purged" )
        self.assertIsNotNone( users.get_user( self.store , self.alice.id ) )

    def test_a_full_target_refuses_a_new_account_but_not_a_merge( self ) -> None:
        count = sum( 1 for user in users.list_users( self.target ) if not user.is_seat )
        self.manager.set_limits( self.to_iid , instances.Limits( max_accounts=count ) )
        self.refused( self.move( self.alice.id ) , 409 , "instance_full" )
        there = [ user for user in users.list_users( self.target ) if not user.is_seat ][ 0 ]
        self.assertEqual( self.move( self.alice.id , into_user_id=there.id , dry_run=True )[ 0 ] , 200 )

    # >>> feature:passwords
    def test_a_username_the_target_has( self ) -> None:
        for store , user_id in ( ( self.store , self.alice.id ) , ( self.target , users.list_users( self.target )[ -1 ].id ) ):
            user = users.get_user( store , user_id )
            user.username = "alice"
            store.put( db.BUCKET_USERS , user.id , user.to_record() )
        self.refused( self.move( self.alice.id ) , 409 , "conflict" )

    # <<< feature:passwords
    # >>> feature:api_keys
    def test_a_service_account_never_moves( self ) -> None:
        self.set_config( api_keys_enabled=True )
        _ , _ , account = portal.connect_portal( self.store , self.owner.id , portal.DEFAULT_PORTAL_NAME , 24 * 3600 )
        self.refused( self.move( account.id ) , 409 , "conflict" )

    def test_an_instance_key_is_not_a_control_key( self ) -> None:
        self.set_config( api_keys_enabled=True )
        credential , _ , _ = portal.connect_portal( self.store , self.owner.id , portal.DEFAULT_PORTAL_NAME , 24 * 3600 )
        self.assertEqual( self.move( self.alice.id , key=credential )[ 0 ] , 404 )
        self.assertEqual( self.move( self.alice.id , key=self.admin_key )[ 0 ] , 404 )
        self.assertIsNotNone( users.get_user( self.store , self.alice.id ) )

    # <<< feature:api_keys
    def test_an_instance_session_is_not_control( self ) -> None:
        self.assertEqual( self.move( self.alice.id , cookie=self.owner_cookie )[ 0 ] , 404 )
        self.assertEqual( self.move( self.alice.id , cookie=self.instance_admin_cookie )[ 0 ] , 404 )
        self.assertIsNotNone( users.get_user( self.store , self.alice.id ) )

"""Moving an account to another instance (portal contract capability
account_transfer, spec AUTH-79..88): POST /api/admin/users/{user_id}/export
on one instance, POST /api/admin/users/{user_id}/import on another. The files
part and the shared bundle vectors are in test_transfer_files.py. Go's twin is
server/routes/transfer_test.go."""
from __future__ import annotations

import gzip
import io
import json
import tarfile
from dataclasses import replace
from typing import Any , Callable

from app.core import config , db , encryption
from app.core.db import Transaction
from app.models import transfer , user_data , users
from app.models import portal  # feature:api_keys
from app.models import shortcuts  # feature:shortcuts
from app.models import webhooks  # feature:webhooks
from app.tests.route_support import RoutesTestCase

PLAYLISTS , TRACKS , NOTES = "test_transfer_playlists" , "test_transfer_tracks" , "test_transfer_notes"
BOARDS = "test_transfer_boards"
BOARDS_NOT_COPIED = "shared with the team"


def export_path( user_id: int ) -> str:
    return f"/api/admin/users/{user_id}/export"


def import_path( user_id: int ) -> str:
    return f"/api/admin/users/{user_id}/import"


def pack( entries: list[ dict[ str , Any ] ] , raw: bytes | None = None ) -> bytes:
    """A bundle from transfer_cases.json's entry lists: each entry has path
    and one of text, json, jsonl, symlink or dir. raw is a whole body."""
    if raw is not None:
        return raw
    buffer = io.BytesIO()
    with tarfile.open( fileobj=buffer , mode="w:gz" , format=tarfile.PAX_FORMAT ) as tar:
        for entry in entries:
            info = tarfile.TarInfo( entry[ "path" ] )
            info.mode = 0o600
            if "symlink" in entry:
                info.type , info.linkname = tarfile.SYMTYPE , entry[ "symlink" ]
                tar.addfile( info )
                continue
            if entry.get( "dir" ):
                info.type , info.mode = tarfile.DIRTYPE , 0o700
                tar.addfile( info )
                continue
            if "text" in entry:
                data = entry[ "text" ].encode()
            elif "json" in entry:
                data = json.dumps( entry[ "json" ] ).encode()
            else:
                data = "".join( json.dumps( line ) + "\n" for line in entry[ "jsonl" ] ).encode()
            info.size = len( data )
            tar.addfile( info , io.BytesIO( data ) )
    return buffer.getvalue()


def unpack( bundle: bytes ) -> dict[ str , bytes ]:
    """An export's entries by path, in order."""
    found: dict[ str , bytes ] = {}
    with tarfile.open( fileobj=io.BytesIO( bundle ) , mode="r:gz" ) as tar:
        for member in tar:
            stream = tar.extractfile( member )
            found[ member.name ] = stream.read() if stream is not None else b""
    return found


def manifest( parts: list[ dict[ str , Any ] ] , name: str = "Alice" , **more: Any ) -> dict[ str , Any ]:
    return {
        "format": 1 , "app": config.APP_SLUG , "exported_at": "2026-12-14T12:00:00Z" ,
        "account": { "id": 7 , "display_name": name , "role": "user" , "expires_at": None } ,
        "parts": parts , "not_transferred": [] , **more ,
    }


def export_tracks( tx: Transaction , user: users.User , out: Any ) -> None:
    for _ , track in tx.all( TRACKS ):
        if track[ "user_id" ] == user.id:
            out.write( track )


def import_tracks( tx: Transaction , user: users.User , reader: Any , ids: user_data.IDMap , options: user_data.CopyOptions ) -> user_data.PartReport:
    """A custom part that points at another: each track at its playlist,
    through the IDMap."""
    report = user_data.PartReport()
    for track in reader:
        playlist = ids.get( "playlists" , track[ "playlist_id" ] )
        if playlist is None:
            report.skipped += 1
            continue
        made = encryption.url_token( 12 )
        tx.put( TRACKS , made , { "id": made , "user_id": user.id , "playlist_id": playlist , "title": track[ "title" ] } )
        report.copied += 1
    return report


def copy_nothing( *_: Any ) -> user_data.PartReport:
    return user_data.PartReport()


def export_boards( tx: Transaction , user: users.User , out: Any ) -> None:
    """A part shared inside one instance and owned by one person (AUTH-87):
    the boards the account owns go with it; boards others own, which it may
    be a member of, stay."""
    for _ , board in tx.all( BOARDS ):
        if board[ "owner_id" ] == user.id:
            out.write( board )


def import_boards( tx: Transaction , user: users.User , reader: Any , ids: user_data.IDMap , options: user_data.CopyOptions ) -> user_data.PartReport:
    report = user_data.PartReport()
    for board in reader:
        made = encryption.url_token( 12 )
        # Its members are accounts of the other instance: none come along.
        tx.put( BOARDS , made , { "id": made , "owner_id": user.id , "name": board[ "name" ] , "members": [] } )
        ids.set( "test_boards" , board[ "id" ] , made )
        report.copied += 1
    return report


class TransferCase( RoutesTestCase ):
    def setUp( self ) -> None:
        super().setUp()
        # The app's own buckets, in every instance made from here on.
        buckets = db.BUCKETS
        db.BUCKETS = buckets + ( PLAYLISTS , TRACKS , NOTES , BOARDS )
        self.addCleanup( setattr , db , "BUCKETS" , buckets )
        self.make_tables( self.store )
        self.alice = users.create_user( self.store , "Alice" , users.ROLE_USER )
        self.bob = users.create_user( self.store , "Bob" , users.ROLE_USER )

    def make_tables( self , store: Any ) -> None:
        connection = store.connect()
        try:
            for bucket in ( PLAYLISTS , TRACKS , NOTES , BOARDS ):
                connection.execute( f'CREATE TABLE IF NOT EXISTS "{bucket}" (key PRIMARY KEY NOT NULL, value BLOB NOT NULL)' )
        finally:
            connection.close()

    def register_parts( self ) -> None:
        """playlists by the helper; tracks, a custom part that moves and
        points at playlists; notes, a custom part with no export; games, not
        copied at all."""
        for remove in (
            user_data.register_user_data_records( "playlists" , PLAYLISTS ) ,
            user_data.register_user_data( "tracks" , copy_nothing , export=export_tracks , import_=import_tracks ) ,
            user_data.register_user_data( "test_notes" , copy_nothing ) ,
            user_data.register_user_data_not_copied( "test_games" , "shared with other players" ) ,
        ):
            self.addCleanup( remove )

    def register_boards( self ) -> None:
        """boards: never copied, yet moved with its owner (AUTH-87)."""
        self.addCleanup( user_data.register_user_data_not_copied( "test_boards" , BOARDS_NOT_COPIED , export=export_boards , import_=import_boards ) )

    def boards_of( self , user_id: int , store: Any = None ) -> list[ str ]:
        return sorted( board[ "name" ] for _ , board in ( store or self.store ).all( BOARDS ) if board[ "owner_id" ] == user_id )

    def put_board( self , owner_id: int , name: str , members: list[ int ] ) -> None:
        board_id = encryption.url_token( 12 )
        self.store.put( BOARDS , board_id , { "id": board_id , "owner_id": owner_id , "name": name , "members": members } )

    def target( self ) -> tuple[ Any , users.User , str ]:
        """Another instance of this server, its owner's cookie, and an
        account there (Alice, again) to import into."""
        _ , store , _ = self.second_instance()
        self.make_tables( store )
        receiver = users.create_user( store , "Alice" , users.ROLE_USER )
        return store , receiver , self.session( users.get_owner_id( store ) , store )

    def put_playlist( self , user_id: int , name: str , store: Any = None ) -> dict[ str , Any ]:
        store = store or self.store
        with store.transaction() as tx:
            number = tx.next_sequence( PLAYLISTS )
            record = { "id": number , "user_id": user_id , "name": name , "songs": [ "a" , "b" ] }
            tx.put( PLAYLISTS , number , record )
        return record

    def playlists_of( self , user_id: int , store: Any = None ) -> dict[ str , dict[ str , Any ] ]:
        return { record[ "name" ]: record for _ , record in ( store or self.store ).all( PLAYLISTS ) if record[ "user_id" ] == user_id }

    def export( self , user_id: int , cookie: str = "" , key: str = "" ) -> Any:
        headers = { "content-type": "application/json" }
        body: dict[ str , Any ] = {}
        if not key:
            cookie = cookie or self.owner_cookie
        if cookie:
            headers[ "cookie" ] = cookie
            body[ "csrf_token" ] = self.csrf( cookie )
        if key:
            headers[ "authorization" ] = "Bearer " + key
        return self.client.post( export_path( user_id ) , headers=headers , content=json.dumps( body ) )

    def exported( self , user_id: int , cookie: str = "" ) -> bytes:
        response = self.export( user_id , cookie )
        self.assertEqual( response.status_code , 200 , response.text )
        self.assertEqual( response.headers[ "content-type" ] , transfer.MEDIA_TYPE )
        return response.content

    def import_( self , user_id: int , bundle: bytes , cookie: str = "" , key: str = "" , query: str = "" , csrf: bool = True ) -> tuple[ int , Any ]:
        headers = { "content-type": transfer.MEDIA_TYPE }
        if not key:
            cookie = cookie or self.owner_cookie
        if cookie:
            headers[ "cookie" ] = cookie
            if csrf:
                headers[ "x-csrf-token" ] = self.csrf( cookie )
        if key:
            headers[ "authorization" ] = "Bearer " + key
        path = import_path( user_id ) + ( "?" + query if query else "" )
        response = self.client.post( path , headers=headers , content=bundle )
        self.check_reply( "POST" , path , response )
        try:
            return response.status_code , response.json()
        except ValueError:
            return response.status_code , {}

    def part( self , reply: Any , name: str ) -> dict[ str , Any ]:
        found = [ each for each in reply[ "parts" ] if each[ "name" ] == name ]
        self.assertEqual( len( found ) , 1 , reply )
        return found[ 0 ]

    def playlists_bundle( self , names: list[ str ] , name: str = "Alice" ) -> bytes:
        lines = [ { "id": number + 1 , "user_id": 7 , "name": each , "songs": [] } for number , each in enumerate( names ) ]
        return pack( [
            { "path": "manifest.json" , "json": manifest( [ { "name": "playlists" , "records": len( lines ) } ] , name ) } ,
            { "path": "parts/playlists.jsonl" , "jsonl": lines } ,
        ] )


class Refusals( TransferCase ):
    def test_both_routes_refuse_in_the_spec_order( self ) -> None:
        other = users.create_user( self.store , "Oli" , users.ROLE_ADMIN )
        bundle = self.playlists_bundle( [] )
        for user_id , status , code in [
            ( 9999 , 404 , "not_found" ) ,
            # The owner, here the instance's seat, is never moved.
            ( self.owner.id , 409 , "conflict" ) ,
        ]:
            response = self.export( user_id )
            self.assertEqual( ( response.status_code , response.json().get( "code" ) ) , ( status , code ) , response.text )
            got , reply = self.import_( user_id , bundle )
            self.assertEqual( ( got , reply.get( "code" ) ) , ( status , code ) , reply )
        # Only the owner (or an instance admin) acts on an admin.
        response = self.export( other.id , self.admin_cookie )
        self.assertEqual( ( response.status_code , response.json().get( "code" ) ) , ( 403 , "owner_required" ) )
        got , reply = self.import_( other.id , bundle , self.admin_cookie )
        self.assertEqual( ( got , reply.get( "code" ) ) , ( 403 , "owner_required" ) , reply )
        self.assertEqual( self.export( other.id , self.instance_admin_cookie ).status_code , 200 )
        # An ordinary account is no admin.
        response = self.export( self.alice.id , self.user_cookie )
        self.assertEqual( ( response.status_code , response.json().get( "code" ) ) , ( 403 , "not_admin" ) )
        got , reply = self.import_( self.alice.id , bundle , self.user_cookie )
        self.assertEqual( ( got , reply.get( "code" ) ) , ( 403 , "not_admin" ) , reply )
        # A browser session's import carries its csrf token in the header.
        got , reply = self.import_( self.alice.id , bundle , csrf=False )
        self.assertEqual( ( got , reply.get( "code" ) ) , ( 403 , "forbidden" ) , reply )

    def test_the_query_is_checked_before_the_bundle( self ) -> None:
        for query , field in [ ( "on_name_clash=replace" , "on_name_clash" ) , ( "dry_run=yes" , "dry_run" ) , ( "dry_run=1" , "dry_run" ) ]:
            status , reply = self.import_( self.alice.id , b"not a bundle" , query=query )
            self.assertEqual( ( status , reply.get( "code" ) , reply.get( "field" ) ) , ( 400 , "invalid" , field ) , ( query , reply ) )
        status , reply = self.import_( self.alice.id , b"not a bundle" , query="on_name_clash=skip&dry_run=true" )
        self.assertEqual( ( status , reply.get( "code" ) ) , ( 400 , "bad_bundle" ) , reply )

    # >>> feature:api_keys
    def test_a_service_account_is_never_moved_but_its_key_moves_others( self ) -> None:
        self.register_parts()
        self.set_config( api_keys_enabled=True )
        credential , _ , account = portal.connect_portal( self.store , self.owner.id , portal.DEFAULT_PORTAL_NAME , 24 * 3600 )
        response = self.export( account.id , key=credential )
        self.assertEqual( ( response.status_code , response.json().get( "code" ) ) , ( 409 , "conflict" ) )
        status , reply = self.import_( account.id , self.playlists_bundle( [] ) , key=credential )
        self.assertEqual( ( status , reply.get( "code" ) ) , ( 409 , "conflict" ) , reply )
        self.assertEqual( self.export( self.alice.id , key=credential ).status_code , 200 )
        self.assertEqual( self.import_( self.bob.id , self.playlists_bundle( [] ) , key=credential )[ 0 ] , 200 )

    # <<< feature:api_keys
    def test_me_lists_account_transfer_before_account_move( self ) -> None:
        capabilities = self.call( "GET" , "/api/me" , cookie=self.owner_cookie )[ 1 ][ "capabilities" ]
        self.assertEqual( capabilities[ -2: ] , [ "account_transfer" , "account_move" ] )


class Moving( TransferCase ):
    def test_a_round_trip_between_two_instances( self ) -> None:
        self.register_parts()
        road = self.put_playlist( self.alice.id , "Road trip" )
        self.put_playlist( self.alice.id , "Favorites" )
        self.store.put( TRACKS , "t1" , { "id": "t1" , "user_id": self.alice.id , "playlist_id": road[ "id" ] , "title": "Song" } )
        self.store.put( NOTES , "n1" , { "id": "n1" , "user_id": self.alice.id , "name": "left behind" } )
        shortcuts.set_shortcuts( self.store , self.alice.id , { "search": "Mod+K" } )  # feature:shortcuts
        bundle = self.exported( self.alice.id )
        # The source is as it was.
        self.assertEqual( set( self.playlists_of( self.alice.id ) ) , { "Road trip" , "Favorites" } )

        entries = unpack( bundle )
        names = list( entries )
        self.assertEqual( names[ 0 ] , "manifest.json" )
        sent = json.loads( entries[ "manifest.json" ] )
        self.assertEqual( ( sent[ "format" ] , sent[ "app" ] , sent[ "account" ][ "display_name" ] ) , ( 1 , config.APP_SLUG , "Alice" ) )
        counts = { each[ "name" ]: each[ "records" ] for each in sent[ "parts" ] }
        self.assertEqual( ( counts[ "playlists" ] , counts[ "tracks" ] ) , ( 2 , 1 ) , sent )
        self.assertEqual( counts.get( "shortcuts" ) , 1 )  # feature:shortcuts
        self.assertEqual( [ each for each in sent[ "not_transferred" ] if each[ "name" ].startswith( "test_" ) ] , [ { "name": "test_notes" , "reason": "not transferable yet" } , { "name": "test_games" , "reason": "shared with other players" } ] )
        self.assertNotIn( "parts/test_notes.jsonl" , entries )
        self.assertLess( names.index( "parts/playlists.jsonl" ) , names.index( "parts/tracks.jsonl" ) )
        self.assertEqual( len( entries[ "parts/playlists.jsonl" ].splitlines() ) , 2 )

        store , receiver , owner_cookie = self.target()
        status , reply = self.import_( receiver.id , bundle , owner_cookie )
        self.assertEqual( ( status , reply[ "dry_run" ] ) , ( 200 , False ) , reply )
        wanted = [ "themes" ]  # feature:appearance
        wanted = []  # feature:!appearance
        wanted.append( "shortcuts" )  # feature:shortcuts
        wanted.append( "files" )  # feature:files
        wanted += [ "playlists" , "tracks" ]
        self.assertEqual( [ each[ "name" ] for each in reply[ "parts" ] ] , wanted )
        self.assertEqual( reply[ "not_transferred" ] , sent[ "not_transferred" ] )
        self.assertEqual( ( self.part( reply , "playlists" )[ "imported" ] , self.part( reply , "tracks" )[ "imported" ] ) , ( 2 , 1 ) , reply )
        moved = self.playlists_of( receiver.id , store )
        self.assertEqual( set( moved ) , { "Road trip" , "Favorites" } )
        # New records with new ids, and the track points at the new playlist.
        [ track ] = [ record for _ , record in store.all( TRACKS ) if record[ "user_id" ] == receiver.id ]
        self.assertEqual( ( track[ "playlist_id" ] , track[ "title" ] ) , ( moved[ "Road trip" ][ "id" ] , "Song" ) )
        self.assertNotEqual( track[ "id" ] , "t1" )
        self.assertEqual( store.all( NOTES ) , [] )
        self.assertEqual( users.get_user( store , receiver.id ).shortcuts , { "search": "Mod+K" } )  # feature:shortcuts

    def test_a_failing_part_leaves_nothing( self ) -> None:
        self.register_parts()
        self.put_playlist( self.alice.id , "Road trip" )

        def broken( *_: Any ) -> user_data.PartReport:
            raise RuntimeError( "broken on purpose" )

        def export_one( tx: Transaction , user: users.User , out: Any ) -> None:
            out.write( { "id": 1 } )

        remove = user_data.register_user_data( "broken" , copy_nothing , export=export_one , import_=broken )
        bundle = self.exported( self.alice.id )
        self.assertEqual( self.import_( self.bob.id , bundle )[ 0 ] , 500 )
        self.assertEqual( self.playlists_of( self.bob.id ) , {} )
        remove()
        # The same bundle, now with a part this build does not know.
        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( ( status , reply.get( "code" ) ) , ( 409 , "unknown_part" ) , reply )
        self.assertIn( "broken" , reply[ "error" ] )
        self.assertEqual( self.playlists_of( self.bob.id ) , {} )

    def test_the_three_clash_modes( self ) -> None:
        self.register_parts()
        bundle = self.playlists_bundle( [ "Favorites" , "Road trip" ] )
        for mode , imported , skipped , names in [
            ( "" , 2 , 0 , { "favorites" , "Favorites (from Alice)" , "Road trip" } ) ,
            ( "suffix" , 2 , 0 , { "favorites" , "Favorites (from Alice)" , "Road trip" } ) ,
            ( "merge" , 2 , 0 , { "favorites" , "Favorites (from Alice)" , "Road trip" } ) ,
            ( "skip" , 1 , 1 , { "favorites" , "Road trip" } ) ,
        ]:
            with self.subTest( mode=mode ):
                for key , _ in self.store.all( PLAYLISTS ):
                    self.store.delete( PLAYLISTS , key )
                self.put_playlist( self.bob.id , "favorites" )
                status , reply = self.import_( self.bob.id , bundle , query=f"on_name_clash={mode}" if mode else "" )
                got = self.part( reply , "playlists" )
                self.assertEqual( ( status , got[ "imported" ] , got[ "skipped" ] , got[ "merged" ] , got[ "clashes" ] ) , ( 200 , imported , skipped , 0 , [ "Favorites" ] ) , reply )
                self.assertEqual( set( self.playlists_of( self.bob.id ) ) , names )

    def test_a_dry_run_writes_nothing_and_says_the_same( self ) -> None:
        self.register_parts()
        # >>> feature:webhooks
        self.set_config( webhooks=replace( self.holder.get().webhooks , enabled=True ) )
        _ , hook = webhooks.create_webhook( self.store , "x" , "https://a.example" , [ webhooks.EVENT_USER_IMPORTED ] , self.owner.id )
        # <<< feature:webhooks
        bundle = self.playlists_bundle( [ "Road trip" ] )
        status , dry = self.import_( self.bob.id , bundle , query="dry_run=true" )
        self.assertEqual( ( status , dry[ "dry_run" ] , self.part( dry , "playlists" )[ "imported" ] ) , ( 200 , True , 1 ) , dry )
        self.assertEqual( self.playlists_of( self.bob.id ) , {} )
        self.assertEqual( webhooks.list_deliveries( self.store , hook.id ) , [] )  # feature:webhooks
        status , real = self.import_( self.bob.id , bundle , query="dry_run=false" )
        self.assertEqual( ( status , real[ "dry_run" ] ) , ( 200 , False ) )
        self.assertEqual( { **dry , "dry_run": False } , real )

    def test_a_part_with_no_records_may_leave_its_file_out( self ) -> None:
        self.register_parts()
        bundle = pack( [ { "path": "manifest.json" , "json": manifest( [ { "name": "playlists" , "records": 0 } , { "name": "tracks" , "records": 0 } ] ) } ] )
        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( ( status , self.part( reply , "tracks" )[ "imported" ] ) , ( 200 , 0 ) , reply )
        # One with records may not.
        bundle = pack( [ { "path": "manifest.json" , "json": manifest( [ { "name": "playlists" , "records": 1 } ] ) } ] )
        self.assertEqual( self.import_( self.bob.id , bundle )[ 1 ].get( "code" ) , "bad_bundle" )

    def test_what_the_source_left_behind_is_named( self ) -> None:
        self.register_parts()
        bundle = pack( [ { "path": "manifest.json" , "json": manifest( [] , not_transferred=[ { "name": "tracks" , "reason": "older build" } ] ) } ] )
        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( status , 200 , reply )
        self.assertIn( { "name": "tracks" , "reason": "older build" } , reply[ "not_transferred" ] )
        self.assertNotIn( "tracks" , [ each[ "name" ] for each in reply[ "parts" ] ] )
        self.assertEqual( self.part( reply , "playlists" )[ "imported" ] , 0 )

    # >>> feature:shortcuts
    def test_settings_go_only_to_an_account_with_none_of_its_own( self ) -> None:
        shortcuts.set_shortcuts( self.store , self.alice.id , { "search": "Mod+K" , "save": "Mod+S" } )
        shortcuts.set_shortcuts( self.store , self.bob.id , { "save": "Mod+Shift+S" } )
        status , reply = self.import_( self.bob.id , self.exported( self.alice.id ) )
        self.assertEqual( ( status , self.part( reply , "shortcuts" )[ "skipped" ] ) , ( 200 , 2 ) , reply )
        self.assertEqual( users.get_user( self.store , self.bob.id ).shortcuts , { "save": "Mod+Shift+S" } )

    # <<< feature:shortcuts


class NeverCopiedButMoved( TransferCase ):
    """A part registered as not copied that has an export and an import
    (AUTH-87): it moves with its owner, and a copy or a mirror still leaves
    it out."""

    def setUp( self ) -> None:
        super().setUp()
        self.register_parts()
        self.register_boards()
        self.put_board( self.alice.id , "Plan" , [ self.bob.id ] )
        self.put_board( self.bob.id , "Bob's" , [ self.alice.id ] )

    def test_it_moves_with_its_records( self ) -> None:
        bundle = self.exported( self.alice.id )
        sent = json.loads( unpack( bundle )[ "manifest.json" ] )
        self.assertIn( { "name": "test_boards" , "records": 1 } , sent[ "parts" ] )
        self.assertNotIn( "test_boards" , [ each[ "name" ] for each in sent[ "not_transferred" ] ] )
        store , receiver , owner_cookie = self.target()
        status , reply = self.import_( receiver.id , bundle , owner_cookie )
        self.assertEqual( ( status , self.part( reply , "test_boards" )[ "imported" ] ) , ( 200 , 1 ) , reply )
        self.assertNotIn( "test_boards" , [ each[ "name" ] for each in reply[ "not_transferred" ] ] )
        self.assertEqual( self.boards_of( receiver.id , store ) , [ "Plan" ] )

    def test_copy_from_still_leaves_it_out( self ) -> None:
        cookie = self.owner_cookie
        status , reply = self.call( "POST" , f"/api/admin/users/{self.bob.id}/copy-from" , cookie=cookie , body={ "from_user_id": self.alice.id , "csrf_token": self.csrf( cookie ) } )
        self.assertEqual( status , 200 , reply )
        self.assertIn( { "name": "test_boards" , "reason": BOARDS_NOT_COPIED } , reply[ "not_copied" ] )
        self.assertNotIn( "test_boards" , [ each[ "name" ] for each in reply[ "parts" ] ] )
        self.assertEqual( self.boards_of( self.bob.id ) , [ "Bob's" ] )

    def test_a_mirror_leaves_it_out( self ) -> None:
        cookie = self.owner_cookie
        status , reply = self.call( "POST" , "/api/admin/mirrors" , cookie=cookie , body={ "from_user_id": self.alice.id , "to_user_id": self.bob.id , "csrf_token": self.csrf( cookie ) } )
        self.assertEqual( status , 200 , reply )
        self.assertIn( { "name": "test_boards" , "reason": BOARDS_NOT_COPIED } , reply[ "mirror" ][ "not_mirrored" ] )
        self.assertNotIn( "test_boards" , [ each[ "name" ] for each in reply[ "mirror" ][ "last_report" ] ] )
        self.assertEqual( self.boards_of( self.bob.id ) , [ "Bob's" ] )


class Limits( TransferCase ):
    def test_the_body_is_held_to_transfer_max_bytes_as_sent( self ) -> None:
        self.register_parts()
        # Stored, not compressed: the body is a little larger than the tar.
        whole = gzip.decompress( self.playlists_bundle( [ f"List {number}" for number in range( 200 ) ] ) )
        bundle = gzip.compress( whole , compresslevel=0 )
        self.set_config( transfer_max_bytes=len( whole ) )
        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( ( status , reply.get( "code" ) ) , ( 413 , "too_large" ) , reply )
        self.set_config( transfer_max_bytes=len( bundle ) )
        self.assertEqual( self.import_( self.bob.id , bundle )[ 0 ] , 200 )

    def test_a_gzip_bomb_is_refused_as_it_unpacks( self ) -> None:
        self.register_parts()
        line = json.dumps( { "id": 1 , "user_id": 7 , "name": "x" + " " * ( 4 * 1024 * 1024 ) } ) + "\n"
        bundle = pack( [
            { "path": "manifest.json" , "json": manifest( [ { "name": "playlists" , "records": 1 } ] ) } ,
            { "path": "parts/playlists.jsonl" , "text": line } ,
        ] )
        self.assertLess( len( bundle ) , 64 * 1024 )
        self.set_config( transfer_max_bytes=1024 * 1024 )
        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( ( status , reply.get( "code" ) ) , ( 413 , "too_large" ) , reply )
        self.assertEqual( self.playlists_of( self.bob.id ) , {} )

    def test_the_server_body_limit_does_not_apply( self ) -> None:
        self.register_parts()
        names = [ encryption.url_token( 600 ) for _ in range( 2000 ) ]
        bundle = self.playlists_bundle( names )
        self.assertGreater( len( bundle ) , self.cfg.body_limit_bytes )
        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( ( status , self.part( reply , "playlists" )[ "imported" ] ) , ( 200 , 2000 ) , reply.get( "error" ) )

    def test_a_gzip_of_two_members_reads_as_one( self ) -> None:
        self.register_parts()
        whole = gzip.decompress( self.playlists_bundle( [ "Road trip" ] ) )
        bundle = gzip.compress( whole[ :700 ] ) + gzip.compress( whole[ 700: ] )
        self.assertEqual( self.import_( self.bob.id , bundle )[ 0 ] , 200 )
        self.assertEqual( set( self.playlists_of( self.bob.id ) ) , { "Road trip" } )


class MovedDelete( TransferCase ):
    """Deleting an account that moved away (AUTH-89): with moved, each part's
    left removes what the move took along; without it the delete is
    AUTH-24's."""

    def setUp( self ) -> None:
        super().setUp()
        self.register_parts()
        self.left: list[ int ] = []
        self.addCleanup( user_data.register_user_data( "left_probe" , copy_nothing , left=lambda tx , user: self.left.append( user.id ) ) )
        for user in ( self.alice , self.bob ):
            self.put_playlist( user.id , "Road trip" )
            self.store.put( TRACKS , f"t{user.id}" , { "id": f"t{user.id}" , "user_id": user.id , "playlist_id": 1 , "title": "Song" } )
        # >>> feature:webhooks
        self.set_config( webhooks=replace( self.holder.get().webhooks , enabled=True ) )
        _ , self.hook = webhooks.create_webhook( self.store , "x" , "https://a.example" , [ webhooks.EVENT_USER_DELETED ] , self.owner.id )
        # <<< feature:webhooks

    def delete( self , user_id: int , **body: Any ) -> tuple[ int , Any ]:
        cookie = self.owner_cookie
        return self.call( "POST" , f"/api/admin/users/{user_id}/delete" , cookie=cookie , body={ **body , "csrf_token": self.csrf( cookie ) } )

    # >>> feature:webhooks
    def deleted_events( self ) -> list[ dict[ str , Any ] ]:
        return [ json.loads( delivery.body )[ "data" ] for delivery in webhooks.list_deliveries( self.store , self.hook.id ) ]

    # <<< feature:webhooks
    def test_a_moved_delete_takes_what_moved( self ) -> None:
        status , reply = self.delete( self.alice.id , moved=True )
        self.assertEqual( status , 200 , reply )
        self.assertEqual( self.playlists_of( self.alice.id ) , {} )
        self.assertEqual( set( self.playlists_of( self.bob.id ) ) , { "Road trip" } )
        self.assertEqual( self.left , [ self.alice.id ] )
        # A part with no left keeps AUTH-24's behaviour.
        self.assertIsNotNone( self.store.get( TRACKS , f"t{self.alice.id}" ) )
        self.assertEqual( self.deleted_events() , [ { "user_id": self.alice.id , "moved": True } ] )  # feature:webhooks

    def test_a_plain_delete_is_unchanged( self ) -> None:
        status , reply = self.delete( self.alice.id )
        self.assertEqual( status , 200 , reply )
        self.assertEqual( set( self.playlists_of( self.alice.id ) ) , { "Road trip" } )
        self.assertEqual( self.left , [] )
        self.assertEqual( self.deleted_events() , [ { "user_id": self.alice.id } ] )  # feature:webhooks

    def test_bulk_delete_takes_moved_per_item( self ) -> None:
        cookie = self.owner_cookie
        body = { "items": [ { "user_id": self.alice.id , "moved": True } , { "user_id": self.bob.id } ] , "csrf_token": self.csrf( cookie ) }
        status , reply = self.call( "POST" , "/api/bulk/admin/users/delete" , cookie=cookie , body=body )
        self.assertEqual( ( status , reply[ "done" ] ) , ( 200 , 2 ) , reply )
        self.assertEqual( self.playlists_of( self.alice.id ) , {} )
        self.assertEqual( set( self.playlists_of( self.bob.id ) ) , { "Road trip" } )
        self.assertEqual( self.left , [ self.alice.id ] )

    def test_settings_go_with_a_moved_account( self ) -> None:
        record = self.store.get( db.BUCKET_USERS , self.alice.id )
        record[ "themes" ] , record[ "theme_id" ] = [ { "id": "mine" } ] , "mine"  # feature:appearance
        record[ "shortcuts" ] = { "search": "Mod+K" }  # feature:shortcuts
        self.store.put( db.BUCKET_USERS , self.alice.id , record )
        parts = { part.name: part for part in user_data.all_parts() }
        with self.store.transaction() as tx:
            user = users.User.from_record( tx.get( db.BUCKET_USERS , self.alice.id ) )
            for name in ( "themes" , "shortcuts" ):
                if name in parts:
                    parts[ name ].left( tx , user )
        left = self.store.get( db.BUCKET_USERS , self.alice.id )
        self.assertEqual( ( left.get( "themes" ) , left.get( "theme_id" ) ) , ( None , "" ) )  # feature:appearance
        self.assertEqual( left.get( "shortcuts" ) , {} )  # feature:shortcuts


# >>> feature:webhooks
class Events( TransferCase ):
    def test_export_and_import_send_their_events( self ) -> None:
        self.register_parts()
        self.put_playlist( self.alice.id , "Road trip" )
        self.set_config( webhooks=replace( self.holder.get().webhooks , enabled=True ) )
        _ , hook = webhooks.create_webhook( self.store , "x" , "https://a.example" , [ webhooks.EVENT_USER_EXPORTED , webhooks.EVENT_USER_IMPORTED ] , self.owner.id )
        bundle = self.exported( self.alice.id )
        self.assertEqual( self.import_( self.bob.id , bundle )[ 0 ] , 200 )
        sent = { delivery.event: json.loads( delivery.body )[ "data" ] for delivery in webhooks.list_deliveries( self.store , hook.id ) }
        self.assertEqual( set( sent ) , { "user.exported" , "user.imported" } )
        self.assertEqual( sent[ "user.exported" ][ "user_id" ] , self.alice.id )
        self.assertIn( { "name": "playlists" , "records": 1 } , sent[ "user.exported" ][ "parts" ] )
        imported = sent[ "user.imported" ]
        self.assertEqual( ( imported[ "user_id" ] , imported[ "from_display_name" ] ) , ( self.bob.id , "Alice" ) )
        self.assertIn( { "name": "playlists" , "imported": 1 , "merged": 0 , "skipped": 0 } , imported[ "parts" ] )


# <<< feature:webhooks
class Reading( TransferCase ):
    """The bundle reader on its own: what it refuses, whatever the route."""

    def read( self , bundle: bytes , limit: int = 1 << 30 ) -> Callable[ [] , Any ]:
        reader = transfer.BundleReader( io.BytesIO( bundle ) , limit )
        return lambda: ( reader.read_manifest( { part.name for part in user_data.all_parts() } ) , list( reader.entries() ) )

    def test_nothing_from_the_tar_names_a_path( self ) -> None:
        for path in ( "/etc/passwd" , "files/../../x" , "./manifest.json" , "parts/../x.jsonl" , "files/a/b" , "parts/x.json" ):
            bundle = pack( [ { "path": "manifest.json" , "json": manifest( [] ) } , { "path": path , "text": "x" } ] )
            with self.subTest( path=path ) , self.assertRaises( transfer.BadBundleError ):
                self.read( bundle )()

    def test_a_newer_format_is_refused_before_the_rest_of_the_manifest( self ) -> None:
        bundle = pack( [ { "path": "manifest.json" , "json": { "format": 2 } } ] )
        with self.assertRaises( transfer.FormatUnsupportedError ):
            self.read( bundle )()

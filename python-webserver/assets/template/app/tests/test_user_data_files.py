# whole-file feature:files
"""The files part of a copy (app/models/user_data_files.py): a new record, a
new id and a new file key for each file, the bytes sealed again under it, so
either copy outlives the other. Go's twin is
server/routes/user_data_files_test.go."""
from __future__ import annotations

from app.core.config import FILE_CHUNK_BYTES as CHUNK
from app.models import files , users
from app.tests.route_support import RoutesTestCase
from app.tests import test_files_routes


class CopiedFiles( RoutesTestCase ):
    # The upload helpers of test_files_routes, without its tests.
    post = test_files_routes.FilesRoutes.post
    piece = test_files_routes.FilesRoutes.piece
    uploaded = test_files_routes.FilesRoutes.uploaded

    def post_copy( self , to: int , **body: object ) -> tuple[ int , dict ]:
        return self.post( f"/api/admin/users/{to}/copy-from" , self.owner_cookie , **body )

    def test_copied_files_get_their_own_ids_and_keys( self ) -> None:
        alice = users.create_user( self.store , "Alice" , users.ROLE_USER )
        bob = users.create_user( self.store , "Bob" , users.ROLE_USER )
        alice_cookie , bob_cookie = self.session( alice.id ) , self.session( bob.id )
        content = bytes( range( 256 ) ) * ( CHUNK * 2 // 256 + 100 )
        original = self.uploaded( alice_cookie , "notes.txt" , content )
        self.uploaded( bob_cookie , "notes.txt" , b"bob's own" )

        # A dry run counts the file and writes nothing.
        status , reply = self.post_copy( bob.id , from_user_id=alice.id , dry_run=True )
        part = next( each for each in reply[ "parts" ] if each[ "name" ] == "files" )
        self.assertEqual( ( status , part[ "copied" ] ) , ( 200 , 1 ) , reply )
        self.assertEqual( len( files.list_files( self.store , bob.id ) ) , 1 , "a dry run wrote" )
        self.assertEqual( sorted( path.name for path in self.store.files_dir.iterdir() ) , sorted( file.id for file in files.list_files( self.store ) ) )

        status , reply = self.post_copy( bob.id , from_user_id=alice.id , on_name_clash="merge" )
        part = next( each for each in reply[ "parts" ] if each[ "name" ] == "files" )
        self.assertEqual( ( status , part[ "copied" ] , part[ "merged" ] ) , ( 200 , 1 , 0 ) , reply )
        copied = next( ( file for file in files.list_files( self.store , bob.id ) if file.name == "notes (from Alice).txt" ) , None )
        source = files.get_file( self.store , original )
        self.assertIsNotNone( copied )
        self.assertNotEqual( copied.id , source.id )
        self.assertNotEqual( copied.key , source.key )
        self.assertEqual( ( copied.size , copied.chunks , copied.type ) , ( source.size , source.chunks , source.type ) )

        # Bob reads his copy, which has its own path on disk; deleting Alice's
        # leaves it whole.
        self.assertEqual( self.post( f"/api/files/{original}/delete" , alice_cookie )[ 0 ] , 200 )
        response = self.request( "GET" , f"/api/files/{copied.id}/download" , cookie=bob_cookie )
        self.assertEqual( ( response.status_code , response.content == content ) , ( 200 , True ) )

    def test_a_file_whose_bytes_are_missing_is_skipped_and_skip_leaves_a_clash_out( self ) -> None:
        alice = users.create_user( self.store , "Alice" , users.ROLE_USER )
        bob = users.create_user( self.store , "Bob" , users.ROLE_USER )
        lost = self.uploaded( self.session( alice.id ) , "lost.txt" , b"gone" )
        self.uploaded( self.session( alice.id ) , "kept.txt" , b"here" )
        self.uploaded( self.session( bob.id ) , "KEPT.txt " , b"bob's" )
        files.finished_path( self.store , lost ).unlink()
        status , reply = self.post_copy( bob.id , from_user_id=alice.id , on_name_clash="skip" )
        part = next( each for each in reply[ "parts" ] if each[ "name" ] == "files" )
        self.assertEqual( ( status , part[ "copied" ] , part[ "skipped" ] , part[ "clashes" ] ) , ( 200 , 0 , 2 , [ "kept.txt" ] ) , reply )
        self.assertEqual( len( files.list_files( self.store , bob.id ) ) , 1 )
        # Under suffix the missing file is still skipped, and the other copied.
        status , reply = self.post_copy( bob.id , from_user_id=alice.id )
        part = next( each for each in reply[ "parts" ] if each[ "name" ] == "files" )
        self.assertEqual( ( status , part[ "copied" ] , part[ "skipped" ] ) , ( 200 , 1 , 1 ) , reply )

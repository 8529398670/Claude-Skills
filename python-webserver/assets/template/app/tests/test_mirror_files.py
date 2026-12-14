# whole-file feature:files
"""The files part of a mirror (app/models/mirror_files.py): a new file is
copied with its own id and key; after that its name and deleted mark follow.
Go's twin is server/routes/mirror_files_test.go."""
from __future__ import annotations

from app.core.config import FILE_CHUNK_BYTES as CHUNK
from app.core.db import BUCKET_FILES
from app.models import files , users
from app.tests.route_support import RoutesTestCase
from app.tests import test_files_routes


class MirroredFiles( RoutesTestCase ):
    # The upload helpers of test_files_routes, without its tests.
    post = test_files_routes.FilesRoutes.post
    piece = test_files_routes.FilesRoutes.piece
    uploaded = test_files_routes.FilesRoutes.uploaded

    def test_mirrored_files_follow_their_originals( self ) -> None:
        alice = users.create_user( self.store , "Alice" , users.ROLE_USER )
        bob = users.create_user( self.store , "Bob" , users.ROLE_USER )
        alice_cookie , bob_cookie = self.session( alice.id ) , self.session( bob.id )
        content = b"mirror" * ( CHUNK * 2 // 6 + 100 )
        original = self.uploaded( alice_cookie , "notes.txt" , content )
        self.uploaded( bob_cookie , "notes.txt" , b"bob's own" )

        status , reply = self.post( "/api/admin/mirrors" , self.owner_cookie , from_user_id=alice.id , to_user_id=bob.id )
        self.assertEqual( status , 200 , reply )
        mirror = reply[ "mirror" ]
        part = next( each for each in mirror[ "last_report" ] if each[ "name" ] == "files" )
        self.assertEqual( part[ "copied" ] , 1 , mirror )

        def copy_of() -> files.File | None:
            """Bob's copy of Alice's file, deleted or not."""
            found = ( files.File.from_record( record ) for _ , record in self.store.all( BUCKET_FILES ) )
            return next( ( file for file in found if file.user_id == bob.id and file.name != "notes.txt" and file.state == files.READY ) , None )

        copied = copy_of()
        source = files.get_file( self.store , original )
        self.assertIsNotNone( copied )
        self.assertEqual( copied.name , "notes (from Alice).txt" )
        self.assertNotEqual( copied.id , source.id )
        self.assertNotEqual( copied.key , source.key )
        response = self.request( "GET" , f"/api/files/{copied.id}/download" , cookie=bob_cookie )
        self.assertEqual( ( response.status_code , response.content == content ) , ( 200 , True ) )

        def sync() -> dict:
            status , reply = self.post( f"/api/admin/mirrors/{mirror['id']}/sync" , self.owner_cookie )
            self.assertEqual( status , 200 , reply )
            return next( each for each in reply[ "mirror" ][ "last_report" ] if each[ "name" ] == "files" )

        # A rename follows.
        status , reply = self.post( f"/api/files/{original}/rename" , alice_cookie , name="plans.txt" )
        self.assertEqual( status , 200 , reply )
        got = sync()
        self.assertEqual( got[ "updated" ] , 1 , got )
        self.assertEqual( copy_of().name , "plans.txt" )
        # So does a delete, which is soft, and the restore.
        self.assertEqual( self.post( f"/api/files/{original}/delete" , alice_cookie )[ 0 ] , 200 )
        sync()
        copied = copy_of()
        self.assertTrue( copied is None or copied.deleted , copied )
        self.assertEqual( self.post( f"/api/files/{original}/restore" , alice_cookie )[ 0 ] , 200 )
        sync()
        copied = copy_of()
        self.assertTrue( copied is not None and not copied.deleted , copied )

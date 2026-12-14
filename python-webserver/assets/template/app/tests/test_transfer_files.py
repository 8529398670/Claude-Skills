# whole-file feature:files
"""The files part of moving an account (app/models/transfer_files.py, spec
FILE-33), and the bundle vectors both templates read the same way
(transfer_cases.json, spec AUTH-82). Go's twin is
server/routes/transfer_files_test.go."""
from __future__ import annotations

import json
from dataclasses import replace
from pathlib import Path
from typing import Any

from app.core import config
from app.core.config import FILE_CHUNK_BYTES as CHUNK
from app.core.instances import Limits
from app.models import files , from_iso , users
from app.tests import test_files_routes
from app.tests.test_transfer import TransferCase , pack , unpack

CASES = json.loads( ( Path( __file__ ).parent / "transfer_cases.json" ).read_text( encoding="utf-8" ).replace( "{{app}}" , config.APP_SLUG ) )


class TransferFilesCase( TransferCase ):
    # The upload helpers of test_files_routes, without its tests.
    post = test_files_routes.FilesRoutes.post
    piece = test_files_routes.FilesRoutes.piece
    uploaded = test_files_routes.FilesRoutes.uploaded

    def staged_and_stored( self , store: Any = None ) -> list[ str ]:
        """Every file on disk in an instance, uploads and storage."""
        store = store or self.store
        found = []
        for directory in ( store.uploads_dir , store.files_dir ):
            if directory.is_dir():
                found += [ path.name for path in directory.iterdir() ]
        return sorted( found )

    def download( self , file_id: str , cookie: str ) -> bytes:
        response = self.request( "GET" , f"/api/files/{file_id}/download" , cookie=cookie )
        self.assertEqual( response.status_code , 200 , response.text )
        return response.content


class Vectors( TransferFilesCase ):
    def test_every_malformed_bundle_is_refused_and_leaves_no_bytes( self ) -> None:
        before = self.staged_and_stored()
        for case in CASES[ "refused" ]:
            with self.subTest( case[ "name" ] ):
                raw = case[ "raw_text" ].encode() if "raw_text" in case else None
                status , reply = self.import_( self.bob.id , pack( case.get( "entries" , [] ) , raw ) )
                self.assertEqual( ( status , reply.get( "code" ) ) , ( case[ "status" ] , case[ "code" ] ) , reply )
                if case[ "code" ] == "unknown_part":
                    self.assertIn( "zz_unknown_part" , reply[ "error" ] )
                self.assertEqual( files.list_files( self.store , self.bob.id ) , [] )
                self.assertEqual( self.staged_and_stored() , before )

    def test_the_well_formed_bundle( self ) -> None:
        case = CASES[ "valid" ]
        expect = case[ "expect" ]
        bundle = pack( case[ "entries" ] )
        # A dry run answers the same counts and writes nothing.
        status , dry = self.import_( self.bob.id , bundle , query="dry_run=true" )
        self.assertEqual( ( status , dry[ "dry_run" ] ) , ( 200 , True ) , dry )
        self.assertEqual( { key: value for key , value in self.part( dry , "files" ).items() if key != "clashes" } , expect[ "part" ] )
        self.assertEqual( ( files.list_files( self.store , self.bob.id ) , self.staged_and_stored() ) , ( [] , [] ) )

        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( status , expect[ "status" ] , reply )
        self.assertEqual( { key: value for key , value in self.part( reply , "files" ).items() if key != "clashes" } , expect[ "part" ] )
        made = files.list_files( self.store , self.bob.id )
        cookie = self.session( self.bob.id )
        self.assertEqual( len( made ) , len( expect[ "files" ] ) )
        for file , wanted in zip( made , expect[ "files" ] ):
            self.assertEqual( ( file.name , file.type , file.size ) , ( wanted[ "name" ] , wanted[ "type" ] , wanted[ "size" ] ) )
            self.assertEqual( file.created_at , from_iso( wanted[ "created_at" ] ) )
            self.assertNotEqual( file.id , "f1src" )
            self.assertEqual( self.download( file.id , cookie ) , wanted[ "content" ].encode() )
        # The bytes moved out of uploads/ into storage.
        self.assertEqual( self.staged_and_stored() , [ file.id for file in made ] )
        self.assertEqual( sorted( path.name for path in self.store.files_dir.iterdir() ) , [ file.id for file in made ] )


class MovingFiles( TransferFilesCase ):
    def test_files_move_with_new_ids_and_keys_and_open_there( self ) -> None:
        alice_cookie = self.session( self.alice.id )
        content = bytes( range( 256 ) ) * ( CHUNK * 2 // 256 + 100 )
        big = self.uploaded( alice_cookie , "notes.txt" , content )
        self.uploaded( alice_cookie , "small.bin" , b"tiny" )
        bundle = self.exported( self.alice.id )
        entries = unpack( bundle )
        self.assertEqual( entries[ f"files/{big}" ] , content )
        lines = [ json.loads( line ) for line in entries[ "parts/files.jsonl" ].splitlines() ]
        self.assertEqual( { line[ "name" ] for line in lines } , { "notes.txt" , "small.bin" } )
        self.assertTrue( all( "key" not in line for line in lines ) , "a file's key left the instance" )
        names = list( entries )
        self.assertLess( max( names.index( name ) for name in names if name.startswith( "files/" ) ) , names.index( "parts/files.jsonl" ) )

        store , receiver , owner_cookie = self.target()
        status , reply = self.import_( receiver.id , bundle , owner_cookie )
        self.assertEqual( ( status , self.part( reply , "files" )[ "imported" ] ) , ( 200 , 2 ) , reply )
        source = files.get_file( self.store , big )
        moved = { file.name: file for file in files.list_files( store , receiver.id ) }
        self.assertNotEqual( ( moved[ "notes.txt" ].id , moved[ "notes.txt" ].key ) , ( source.id , source.key ) )
        self.assertEqual( ( moved[ "notes.txt" ].size , moved[ "notes.txt" ].chunks , moved[ "notes.txt" ].created_at ) , ( source.size , source.chunks , source.created_at ) )
        receiver_cookie = self.session( receiver.id , store )
        self.assertEqual( self.download( moved[ "notes.txt" ].id , receiver_cookie ) , content )
        self.assertEqual( self.download( moved[ "small.bin" ].id , receiver_cookie ) , b"tiny" )
        self.assertEqual( list( store.uploads_dir.iterdir() ) , [] )

    def test_a_file_whose_bytes_are_missing_is_left_out_and_skipped( self ) -> None:
        alice_cookie = self.session( self.alice.id )
        lost = self.uploaded( alice_cookie , "lost.txt" , b"gone" )
        self.uploaded( alice_cookie , "kept.txt" , b"here" )
        files.finished_path( self.store , lost ).unlink()
        bundle = self.exported( self.alice.id )
        self.assertNotIn( f"files/{lost}" , unpack( bundle ) )
        status , reply = self.import_( self.bob.id , bundle )
        part = self.part( reply , "files" )
        self.assertEqual( ( status , part[ "imported" ] , part[ "skipped" ] ) , ( 200 , 1 , 1 ) , reply )

    def test_a_file_that_does_not_open_fails_the_export( self ) -> None:
        file_id = self.uploaded( self.session( self.alice.id ) , "notes.txt" , b"secret words" )
        path = files.finished_path( self.store , file_id )
        sealed = bytearray( path.read_bytes() )
        sealed[ -1 ] ^= 1
        path.write_bytes( bytes( sealed ) )
        response = self.export( self.alice.id )
        self.assertNotIn( b"secret words" , response.content )
        status , reply = self.import_( self.bob.id , response.content )
        self.assertEqual( ( status , reply.get( "code" ) ) , ( 400 , "bad_bundle" ) , reply )

    def test_clashes_put_the_suffix_before_the_extension( self ) -> None:
        self.uploaded( self.session( self.alice.id ) , "notes.txt" , b"alice's" )
        self.uploaded( self.session( self.bob.id ) , "NOTES.txt" , b"bob's" )
        bundle = self.exported( self.alice.id )
        status , reply = self.import_( self.bob.id , bundle , query="on_name_clash=skip" )
        self.assertEqual( ( status , self.part( reply , "files" )[ "skipped" ] , self.part( reply , "files" )[ "clashes" ] ) , ( 200 , 1 , [ "notes.txt" ] ) , reply )
        # The staged bytes a skipped record did not take are gone.
        self.assertEqual( self.staged_and_stored() , sorted( file.id for file in files.list_files( self.store ) ) )
        status , reply = self.import_( self.bob.id , bundle , query="on_name_clash=merge" )
        self.assertEqual( status , 200 , reply )
        self.assertIn( "notes (from Alice).txt" , { file.name for file in files.list_files( self.store , self.bob.id ) } )

    def test_a_failing_part_after_the_files_takes_their_bytes_back( self ) -> None:
        self.register_parts()
        self.uploaded( self.session( self.alice.id ) , "notes.txt" , b"alice's" )
        self.put_playlist( self.alice.id , "Road trip" )
        bundle = self.exported( self.alice.id )
        before = self.staged_and_stored()
        entries = unpack( bundle )
        # The playlists part says it has more lines than it holds.
        listed = json.loads( entries[ "manifest.json" ] )
        for part in listed[ "parts" ]:
            if part[ "name" ] == "playlists":
                part[ "records" ] = 5
        broken = [ { "path": "manifest.json" , "json": listed } ] + [ { "path": name , "text": data.decode() } for name , data in entries.items() if name != "manifest.json" ]
        status , reply = self.import_( self.bob.id , pack( broken ) )
        self.assertEqual( ( status , reply.get( "code" ) ) , ( 400 , "bad_bundle" ) , reply )
        self.assertEqual( ( files.list_files( self.store , self.bob.id ) , self.staged_and_stored() ) , ( [] , before ) )
        self.assertEqual( self.playlists_of( self.bob.id ) , {} )

    def test_the_instance_quota_applies_and_the_account_quota_does_not( self ) -> None:
        self.uploaded( self.session( self.alice.id ) , "notes.txt" , b"x" * 1000 )
        bundle = self.exported( self.alice.id )
        self.set_config( files=replace( self.holder.get().files , quota_bytes_per_user=10 ) )
        self.manager.set_limits( self.iid , Limits( storage_bytes=1500 ) )
        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( ( status , reply.get( "code" ) ) , ( 413 , "instance_quota" ) , reply )
        self.assertEqual( files.list_files( self.store , self.bob.id ) , [] )
        self.manager.set_limits( self.iid , Limits( storage_bytes=5000 ) )
        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( ( status , self.part( reply , "files" )[ "imported" ] ) , ( 200 , 1 ) , reply )

    def test_a_gzip_bomb_in_a_file_is_refused_as_it_unpacks( self ) -> None:
        size = 8 * 1024 * 1024
        record = { "id": "big" , "user_id": 7 , "name": "zeros" , "type": "" , "size": size , "chunks": 1 , "received": 1 , "state": "ready" , "created_at": "2026-12-01T10:00:00Z" , "updated_at": "2026-12-01T10:00:00Z" }
        manifest = { **CASES[ "valid" ][ "entries" ][ 0 ][ "json" ] , "parts": [ { "name": "files" , "records": 1 } ] }
        bundle = pack( [ { "path": "manifest.json" , "json": manifest } , { "path": "files/big" , "text": "\0" * size } , { "path": "parts/files.jsonl" , "jsonl": [ record ] } ] )
        self.assertLess( len( bundle ) , 64 * 1024 )
        self.set_config( transfer_max_bytes=1024 * 1024 )
        status , reply = self.import_( self.bob.id , bundle )
        self.assertEqual( ( status , reply.get( "code" ) ) , ( 413 , "too_large" ) , reply )
        self.assertEqual( self.staged_and_stored() , [] )
        self.assertEqual( users.get_user( self.store , self.bob.id ).display_name , "Bob" )


class MovedDeleteFiles( TransferFilesCase ):
    def test_a_moved_delete_takes_the_files_and_their_bytes( self ) -> None:
        cookie = self.session( self.alice.id )
        kept = self.uploaded( cookie , "kept.txt" , b"kept" )
        gone = self.uploaded( cookie , "gone.txt" , b"gone" )
        files.delete_file( self.store , gone , self.alice.id )
        bobs = self.uploaded( self.session( self.bob.id ) , "bob.txt" , b"bob's" )
        owner = self.owner_cookie
        status , reply = self.call( "POST" , f"/api/admin/users/{self.alice.id}/delete" , cookie=owner , body={ "moved": True , "csrf_token": self.csrf( owner ) } )
        self.assertEqual( status , 200 , reply )
        self.assertEqual( [ file.id for file in files.list_files( self.store ) ] , [ bobs ] )
        for file_id in ( kept , gone ):
            self.assertFalse( files.finished_path( self.store , file_id ).exists() , file_id )
        self.assertTrue( files.finished_path( self.store , bobs ).exists() )

    def test_a_plain_delete_leaves_them_for_the_sweep( self ) -> None:
        kept = self.uploaded( self.session( self.alice.id ) , "kept.txt" , b"kept" )
        owner = self.owner_cookie
        status , reply = self.call( "POST" , f"/api/admin/users/{self.alice.id}/delete" , cookie=owner , body={ "csrf_token": self.csrf( owner ) } )
        self.assertEqual( status , 200 , reply )
        self.assertEqual( [ file.id for file in files.list_files( self.store ) ] , [ kept ] )
        self.assertTrue( files.finished_path( self.store , kept ).exists() )

"""The instance registry (spec 14-instances.md): each instance is its own
database under its own root key, a credential works only in its own instance,
archive shuts one and restore opens it, the pool closes only idle databases,
and a server from before instances is moved into one without anyone losing
their way in. Go twin: server/instances/instances_test.go."""
from __future__ import annotations

import json
import tempfile
import unittest
from dataclasses import replace
from datetime import datetime , timedelta , timezone
from pathlib import Path
from unittest import mock

from app.core import config , db , encryption , instances , instances_migrate
from app.models import login_tokens , users
from app.models import api_keys  # feature:api_keys
from app.models.sign_in import SignInRules
from app.tests.support import new_holder

RULES = SignInRules( 3600 )


class InstancesTestCase( unittest.TestCase ):
    def setUp( self ) -> None:
        directory = tempfile.TemporaryDirectory()
        self.addCleanup( directory.cleanup )
        holder , _ = new_holder( self , app_dir=str( Path( directory.name ) / "data" ) )
        self.cfg = holder.boot()
        self.cfg.app_dir.mkdir( parents=True , exist_ok=True )

    def open_manager( self , cfg: config.Config | None = None ) -> instances.Manager:
        cfg = cfg or self.cfg
        manager = instances.Manager.open( replace( cfg , instances=replace( cfg.instances , max_open=2 ) ) )
        self.addCleanup( manager.close )
        return manager

    def acquire( self , manager: instances.Manager , iid: str ) -> db.Store:
        store , release = manager.acquire( iid )
        self.addCleanup( release )
        return store


class RegistryTest( InstancesTestCase ):
    def test_an_instance_is_born_with_its_seat_and_nothing_else( self ) -> None:
        manager = self.open_manager()
        instance = manager.create( "North" )
        self.assertTrue( instances.valid_iid( instance.iid ) )
        self.assertEqual( instance.status , instances.STATUS_ACTIVE )
        store = self.acquire( manager , instance.iid )
        [ seat ] = users.list_users( store )
        self.assertTrue( seat.is_seat )
        self.assertTrue( seat.is_admin )
        self.assertEqual( users.get_owner_id( store ) , seat.id , "the seat is not the instance's owner" )
        self.assertEqual( store.scope , instance.iid )
        self.assertFalse( store.legacy )

    def test_instances_see_only_themselves( self ) -> None:
        manager = self.open_manager()
        north , south = manager.create( "North" ) , manager.create( "South" )
        north_store , south_store = self.acquire( manager , north.iid ) , self.acquire( manager , south.iid )
        users.create_user( north_store , "Nora" , users.ROLE_USER )
        self.assertNotIn( "Nora" , [ user.display_name for user in users.list_users( south_store ) ] , "south sees north's account" )

    def test_an_instance_file_opens_only_under_its_own_root( self ) -> None:
        """A database opened under another instance's root key reads nothing:
        a handle mix-up fails closed (spec INST-11)."""
        manager = self.open_manager()
        north , south = manager.create( "North" ) , manager.create( "South" )
        manager.close()
        with self.assertRaises( Exception , msg="north's records opened under south's key" ):
            foreign = db.open_store( instances.database_path( self.cfg.app_dir , north.iid ) , instances.root( self.cfg.secret_key , south.iid ) , True )
            users.list_users( foreign )

    def test_a_credential_works_only_in_its_own_instance( self ) -> None:
        """A credential issued in one instance is refused by another's
        database, even when presented to it directly (spec INST-12)."""
        manager = self.open_manager()
        north , south = manager.create( "North" ) , manager.create( "South" )
        north_store , south_store = self.acquire( manager , north.iid ) , self.acquire( manager , south.iid )
        nora = users.create_user( north_store , "Nora" , users.ROLE_USER )
        credential , _ = login_tokens.issue_login_link( north_store , nora.id , login_tokens.once( 3600 ) )
        self.assertTrue( credential.startswith( north.iid + "." ) , f"not scoped: {credential}" )
        self.assertIsNone( login_tokens.redeem_login_token( south_store , credential , RULES ) , "south redeemed north's link" )
        # The same id and secret relabelled as south's is no better.
        swapped = south.iid + credential.removeprefix( north.iid )
        self.assertIsNone( login_tokens.redeem_login_token( south_store , swapped , RULES ) , "south redeemed a relabelled link" )
        # Nor the two-part form: no instance made since takes those.
        bare = credential.removeprefix( north.iid + "." )
        self.assertIsNone( login_tokens.redeem_login_token( north_store , bare , RULES ) , "a two-part credential worked in a new instance" )
        self.assertIsNotNone( login_tokens.redeem_login_token( north_store , credential , RULES ) )

    def test_archive_shuts_an_instance_and_restore_opens_it( self ) -> None:
        manager = self.open_manager()
        north = manager.create( "North" )
        manager.archive( north.iid )
        with self.assertRaises( instances.Unknown ):
            manager.acquire( north.iid )
        manager.restore( north.iid )
        self.acquire( manager , north.iid )
        manager.set_offline( north.iid , True )
        with self.assertRaises( instances.Offline ):
            manager.acquire( north.iid )
        manager.set_offline( north.iid , False )
        with self.assertRaises( instances.Unknown ):
            manager.acquire( "AAAAAAAAAAAA" )

    def test_purge_deletes_an_archived_instance_for_good( self ) -> None:
        manager = self.open_manager()
        north = manager.create( "North" )
        manager.archive( north.iid )
        now = datetime.now( timezone.utc )
        self.assertEqual( manager.purge_archived( now , 3600 ) , [] )
        self.assertEqual( manager.purge_archived( now + timedelta( hours=2 ) , 3600 ) , [ north.iid ] )
        self.assertFalse( instances.instance_dir( self.cfg.app_dir , north.iid ).exists() , "files left" )
        with self.assertRaises( instances.Purged ):
            manager.restore( north.iid )

    def test_purge_leaves_an_instance_restored_meanwhile_alone( self ) -> None:
        """The row is read again when it is marked, so a purge that decided on
        an old list deletes nothing (spec INST-34)."""
        manager = self.open_manager()
        north = manager.create( "North" )
        manager.archive( north.iid )
        stale = manager.list()
        manager.restore( north.iid )
        later = datetime.now( timezone.utc ) + timedelta( hours=2 )
        with mock.patch.object( manager , "list" , return_value=stale ):
            self.assertEqual( manager.purge_archived( later , 3600 ) , [] )
        self.assertTrue( instances.database_path( self.cfg.app_dir , north.iid ).is_file() )
        self.assertEqual( manager.refresh( north.iid ).status , instances.STATUS_ACTIVE )

    def test_a_purge_that_could_not_delete_is_finished_by_the_next( self ) -> None:
        manager = self.open_manager()
        north = manager.create( "North" )
        manager.archive( north.iid )
        later = datetime.now( timezone.utc ) + timedelta( hours=2 )
        with mock.patch.object( instances.shutil , "rmtree" , side_effect=OSError( "busy" ) ) , self.assertRaises( ExceptionGroup ):
            manager.purge_archived( later , 3600 )
        with self.assertRaises( instances.Purged ):
            manager.restore( north.iid )
        self.assertTrue( instances.instance_dir( self.cfg.app_dir , north.iid ).exists() )
        self.assertEqual( manager.purge_archived( later , 3600 ) , [] )
        self.assertFalse( instances.instance_dir( self.cfg.app_dir , north.iid ).exists() )

    def test_the_pool_closes_only_idle_databases( self ) -> None:
        """Past max_open the pool lets go of the longest-idle database nothing
        holds, and never one in use."""
        manager = self.open_manager()
        created = [ manager.create( name ) for name in ( "A" , "B" , "C" ) ]
        first , release_first = manager.acquire( created[ 0 ].iid )
        _ , release_second = manager.acquire( created[ 1 ].iid )
        release_second()
        _ , release_third = manager.acquire( created[ 2 ].iid )
        release_third()
        users.list_users( first )  # a database in use was not closed
        release_first()
        release_first()  # twice is harmless


class LegacyServerTest( InstancesTestCase ):
    """A pre-instance server: one app.db with an owner who has a password and
    two-factor, a user, and an API key handed out before."""

    def legacy_server( self ) -> tuple[ users.User , users.User , str ]:
        store = db.open_store( self.cfg.database_path , self.cfg.secret_key , self.cfg.encrypt_at_rest )
        owner = users.create_user( store , "Claire" , users.ROLE_ADMIN )
        alice = users.create_user( store , "Alice" , users.ROLE_USER )
        users.ensure_owner( store )
        key = ""
        # >>> feature:api_keys
        key , _ = api_keys.issue_api_key( store , alice.id , "script" , users.ROLE_USER , 0 )
        self.assertEqual( key.count( "." ) , 1 , f"legacy keys are two-part: {key}" )
        # <<< feature:api_keys
        # >>> feature:files
        files = self.cfg.app_dir / config.STORAGE_DIR_NAME / config.FILES_DIR_NAME
        files.mkdir( parents=True , mode=0o700 )
        ( files / "f1" ).write_bytes( b"bytes" )
        # <<< feature:files
        return owner , alice , key

    def test_moving_an_old_server_keeps_everyone_working( self ) -> None:
        owner , alice , key = self.legacy_server()
        manager = self.open_manager()

        [ moved ] = manager.active()
        self.assertEqual( moved.name , instances_migrate.LEGACY_NAME )
        self.assertEqual( manager.legacy() , ( moved.iid , True ) , "legacy credentials should be on for the moved instance" )

        store = self.acquire( manager , moved.iid )
        # >>> feature:api_keys
        found = api_keys.load_api_key( store , key )
        self.assertIsNotNone( found , "the old key stopped working" )
        self.assertEqual( found[ 1 ].id , alice.id )
        # <<< feature:api_keys
        seat = users.get_user( store , owner.id )
        self.assertTrue( seat is not None and seat.is_seat , seat )

        control_owner = users.get_user( manager.control , users.get_owner_id( manager.control ) )
        self.assertEqual( control_owner.display_name , "Claire" )
        self.assertFalse( control_owner.is_seat )

        home = instances.instance_dir( self.cfg.app_dir , moved.iid )
        self.assertTrue( ( home / config.STORAGE_DIR_NAME / config.FILES_DIR_NAME / "f1" ).exists() , "files did not move" )  # feature:files
        self.assertFalse( self.cfg.database_path.exists() , "app.db should be renamed" )
        self.assertEqual( len( list( self.cfg.database_path.parent.glob( self.cfg.database_path.name + ".before-instances-*" ) ) ) , 1 , "the old database was not kept" )

        # Turning legacy credentials off is for good.
        manager.end_legacy()
        self.assertIsNone( api_keys.load_api_key( store , key ) , "the old key works after legacy credentials ended" )  # feature:api_keys

    # >>> feature:api_keys
    def test_old_credentials_never_reach_a_new_instance( self ) -> None:
        """A second instance never takes credentials from before instances."""
        _ , _ , key = self.legacy_server()
        manager = self.open_manager()
        other = manager.create( "Other" )
        store = self.acquire( manager , other.iid )
        self.assertIsNone( api_keys.load_api_key( store , key ) , "a legacy key resolved in a new instance" )

    # <<< feature:api_keys
    def test_a_move_cut_short_resumes_into_the_same_instance( self ) -> None:
        self.legacy_server()
        iid = instances.new_iid()
        ( self.cfg.app_dir / instances_migrate.JOURNAL_NAME ).write_text( iid + "\n" )
        # A half-written copy from the cut.
        instances.instance_dir( self.cfg.app_dir , iid ).mkdir( mode=0o700 , parents=True )
        partial = instances.database_path( self.cfg.app_dir , iid )
        partial.with_name( partial.name + ".partial" ).write_bytes( b"junk" )
        manager = self.open_manager()
        self.assertEqual( [ row.iid for row in manager.active() ] , [ iid ] )
        self.assertFalse( ( self.cfg.app_dir / instances_migrate.JOURNAL_NAME ).exists() , "journal left behind" )

    def seal_the_old_way( self ) -> None:
        """Rewrite app.db as a version before sealing 2 left it: every record
        under secret.key itself, bound to nothing."""
        key = self.cfg.secret_key
        store = db.Store( self.cfg.database_path , key , True )
        with store._write() as connection:
            for bucket in db._buckets_in( connection ):
                table = db._table( bucket )
                for record_key , value in connection.execute( f"SELECT key, value FROM {table}" ).fetchall():
                    plain = json.dumps( store.decode( bucket , record_key , value ) ).encode()
                    connection.execute( f"UPDATE {table} SET value = ? WHERE key = ?" , ( encryption.xchacha_encrypt_bytes( key , plain ) , record_key ) )
            connection.execute( "DROP TABLE sealing" )
        self.assertTrue( db.sealed_the_old_way( self.cfg.database_path ) )

    def test_an_old_sealed_server_moves_in_one_start( self ) -> None:
        """A server that never ran a version with today's sealing moves in one
        start (spec INST-40), and its old database is kept as it was."""
        _ , alice , key = self.legacy_server()
        self.seal_the_old_way()
        manager = self.open_manager()
        [ moved ] = manager.active()
        store = self.acquire( manager , moved.iid )
        self.assertEqual( users.get_user( store , alice.id ).display_name , "Alice" )
        self.assertIsNotNone( api_keys.load_api_key( store , key ) , "the old key stopped working" )  # feature:api_keys
        [ kept ] = [ path for path in self.cfg.app_dir.glob( "app.db.before-instances-*" ) if not path.name.endswith( ( "-wal" , "-shm" ) ) ]
        self.assertTrue( db.sealed_the_old_way( kept ) , "the move changed the old database" )

    def test_a_dry_run_reads_an_old_sealed_database( self ) -> None:
        self.legacy_server()
        self.seal_the_old_way()
        before = self.cfg.database_path.read_bytes()
        instances_migrate.move_legacy( self.cfg , dry_run=True )
        self.assertEqual( self.cfg.database_path.read_bytes() , before , "a dry run changed app.db" )
        self.assertEqual( list( self.cfg.app_dir.glob( "instances.dry-run-*" ) ) , [] , "a dry run left its copy behind" )

    def test_a_dry_run_changes_nothing( self ) -> None:
        self.legacy_server()
        instances_migrate.move_legacy( self.cfg , dry_run=True )
        self.assertFalse( instances.control_path( self.cfg.app_dir ).exists() , "a dry run made control.db" )
        self.assertTrue( self.cfg.database_path.exists() , "a dry run moved app.db" )

    def test_legacy_use_is_counted_once_per_credential_per_day( self ) -> None:
        """The Instances screen counts the old credentials used in the last 30
        days, kept across a restart and forgotten when they end (spec
        INST-16)."""
        self.legacy_server()
        now = datetime( 2026 , 12 , 10 , 12 , 0 , tzinfo=timezone.utc )
        clock = [ now ]
        original = instances._legacy_clock
        instances._legacy_clock = lambda: clock[ 0 ]
        self.addCleanup( setattr , instances , "_legacy_clock" , original )

        manager = self.open_manager()
        manager.note_legacy_use( "key" , "k1" )
        manager.note_legacy_use( "key" , "k1" )
        manager.note_legacy_use( "session" , "k1" )
        self.assertEqual( manager.legacy_used() , 2 , "one key twice and one session" )
        manager.close()

        clock[ 0 ] = now + timedelta( days=instances.LEGACY_WINDOW_DAYS - 1 )
        manager = self.open_manager()
        self.assertEqual( manager.legacy_used() , 2 , "the count did not survive a restart" )
        manager.note_legacy_use( "link" , "l1" )
        clock[ 0 ] += timedelta( days=2 )
        self.assertEqual( manager.legacy_used() , 1 , "uses past 30 days still count" )

        manager.end_legacy()
        manager.note_legacy_use( "key" , "k2" )
        self.assertEqual( manager.legacy_used() , 0 , "counting after the end" )
        self.assertIsNone( manager.control.get( db.BUCKET_META , instances.META_LEGACY_USES ) , "the count was kept after the end" )

    def test_no_legacy_use_is_counted_without_legacy_credentials( self ) -> None:
        manager = self.open_manager()
        manager.note_legacy_use( "key" , "k1" )
        self.assertEqual( manager.legacy_used() , 0 )


if __name__ == "__main__":
    unittest.main()

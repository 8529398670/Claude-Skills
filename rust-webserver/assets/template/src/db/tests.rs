use std::cell::Cell;
use std::rc::Rc;

use serde_json::{ Value , json };

use super::*;
use crate::errors::refuse;

fn options( root: &Key , encrypt: bool ) -> Options {
    Options { root: root.clone() , encrypt , migrations: &[] }
}

#[test]
fn records_round_trip_sealed_and_plain() {
    for encrypt in [ true , false ] {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join( "app.db" );
        let root = Key::random();
        let store = Store::open( &path , &options( &root , encrypt ) ).unwrap();
        store.write( |tx| tx.put( META , "a" , &json!( { "word": "zanzibar" } ) ) ).unwrap();
        let read: Option<Value> = store.read( |tx| tx.get( META , "a" ) ).unwrap();
        assert_eq!( read , Some( json!( { "word": "zanzibar" } ) ) );
        drop( store );
        let bytes = fs::read( &path ).unwrap();
        let shows = bytes.windows( 8 ).any( |window| window == b"zanzibar" );
        assert_eq!( shows , !encrypt );
        assert_eq!( check_file( &path , &root , encrypt , 0 ).unwrap() , 0 );
    }
}

#[test]
fn moved_record_does_not_open() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open( &folder.path().join( "a.db" ) , &options( &Key::random() , true ) ).unwrap();
    store.write( |tx| tx.put( USERS , 1 , &json!( { "id": 1 } ) ) ).unwrap();
    store
        .write( |tx| {
            let mut table = tx.writer()?.open_table( USERS.table() )?;
            let sealed = table.get( 1u64.to_be_bytes().as_slice() )?.unwrap().value().to_vec();
            table.insert( 2u64.to_be_bytes().as_slice() , sealed.as_slice() )?;
            Ok( () )
        } )
        .unwrap();
    let moved = store.read( |tx| tx.get::<Value>( USERS , 2 ) ).unwrap_err();
    assert!( format!( "{moved:#}" ).contains( "wrong secret.key" ) , "{moved:#}" );
}

#[test]
fn failed_write_and_dry_run_leave_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open( &folder.path().join( "a.db" ) , &options( &Key::random() , true ) ).unwrap();
    let ran = Rc::new( Cell::new( false ) );
    let failed: Result<()> = store.write( |tx| {
        let ran = ran.clone();
        tx.after_commit( move || ran.set( true ) );
        tx.put( META , "a" , &1 )?;
        Err( refuse( 409 , "no" ).into() )
    } );
    assert!( failed.is_err() );
    store.dry_run( |tx| tx.put( META , "a" , &1 ) ).unwrap();
    assert_eq!( store.read( |tx| tx.get::<u64>( META , "a" ) ).unwrap() , None );
    assert!( !ran.get() );
    store
        .write( |tx| {
            let ran = ran.clone();
            tx.after_commit( move || ran.set( true ) );
            Ok( () )
        } )
        .unwrap();
    assert!( ran.get() );
}

#[test]
fn ids_grow_and_are_not_reused() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open( &folder.path().join( "a.db" ) , &options( &Key::random() , true ) ).unwrap();
    for expected in 1..=3u64 {
        let id = store
            .write( |tx| {
                let id = tx.next_id( USERS )?;
                tx.put( USERS , id , &json!( { "id": id } ) )?;
                tx.delete( USERS , id )?;
                Ok( id )
            } )
            .unwrap();
        assert_eq!( id , expected );
    }
}

#[test]
fn scans_change_what_they_walk() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open( &folder.path().join( "a.db" ) , &options( &Key::random() , true ) ).unwrap();
    store
        .write( |tx| {
            for n in 0..10u64 {
                tx.put( META , format!( "n{n}" ) , &n )?;
            }
            assert_eq!( tx.delete_where::<u64>( META , |n| n % 2 == 0 )? , 5 );
            assert_eq!( tx.update::<u64>( META , "n1" , |n| Ok( *n += 10 ) )? , Some( 11 ) );
            assert_eq!( tx.update::<u64>( META , "n0" , |_| Ok( () ) )? , None );
            assert_eq!( tx.list::<u64>( META )? , [ 11 , 3 , 5 , 7 , 9 ] );
            assert_eq!( tx.entries_from::<u64>( META , b"n3" )?.len() , 1 );
            Ok( () )
        } )
        .unwrap();
}

#[test]
fn migrations_run_once_and_keep_a_copy() {
    const STEPS: &[ Migration ] = &[ Migration {
        name: "rename word",
        up: |tx| {
            for ( key , mut record ) in tx.entries::<Value>( FILES )? {
                record[ "new" ] = record[ "old" ].take();
                tx.put( FILES , key , &record )?;
            }
            Ok( () )
        },
    } ];
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join( "a.db" );
    let old = options( &Key::random() , true );
    let new = Options { migrations: STEPS , ..old.clone() };
    let store = Store::open( &path , &old ).unwrap();
    store.write( |tx| tx.put( FILES , "f" , &json!( { "old": 1 } ) ) ).unwrap();
    drop( store );
    for _ in 0..2 {
        let store = Store::open( &path , &new ).unwrap();
        assert_eq!( store.schema_version().unwrap() , 1 );
        let record: Value = store.read( |tx| tx.get( FILES , "f" ) ).unwrap().unwrap();
        assert_eq!( record[ "new" ] , 1 );
    }
    let copies = fs::read_dir( folder.path() )
        .unwrap()
        .filter( |entry| {
            entry.as_ref().unwrap().file_name().to_string_lossy().contains( ".before-migration-v0-" )
        } )
        .count();
    assert_eq!( copies , 1 );
    let refused = Store::open( &path , &old ).err().unwrap();
    assert!( refused.to_string().contains( "newer version" ) , "{refused}" );
}

#[test]
fn rekeyed_file_opens_with_the_new_key_only() {
    let folder = tempfile::tempdir().unwrap();
    let ( path , copy ) = ( folder.path().join( "a.db" ) , folder.path().join( "b.db" ) );
    let ( old , new ) = ( Key::random() , Key::random() );
    let store = Store::open( &path , &options( &old , true ) ).unwrap();
    let sealed = store.key( "totp" ).seal_text( "JBSWY3DP" );
    store
        .write( |tx| {
            let id = tx.next_id( USERS )?;
            tx.put( USERS , id , &json!( { "id": id , "totp_secret": sealed , "other": "kept" } ) )
        } )
        .unwrap();
    store.snapshot( &copy ).unwrap();
    let fields = [ SealedField { bucket: USERS , field: "totp_secret" , purpose: "totp" } ];
    rekey_file( &copy , &old , &new , true , &fields ).unwrap();
    assert!( check_file( &copy , &old , true , 0 ).is_err() );
    check_file( &copy , &new , true , 0 ).unwrap();
    let store = Store::open( &copy , &options( &new , true ) ).unwrap();
    let user: Value = store.read( |tx| tx.get( USERS , 1 ) ).unwrap().unwrap();
    assert_eq!( user[ "other" ] , "kept" );
    let secret = store.key( "totp" ).open_text( user[ "totp_secret" ].as_str().unwrap() ).unwrap();
    assert_eq!( secret , "JBSWY3DP" );
    assert_eq!( store.write( |tx| tx.next_id( USERS ) ).unwrap() , 2 );
}

#[test]
fn open_file_is_locked() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join( "a.db" );
    let store = Store::open( &path , &options( &Key::random() , true ) ).unwrap();
    assert!( Database::builder().create( &path ).is_err() );
    drop( store );
    assert!( Database::builder().create( &path ).is_ok() );
}

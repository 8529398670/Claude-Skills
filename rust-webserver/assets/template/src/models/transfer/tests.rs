// whole-file feature:files
use std::io::Cursor;

use serde_json::json;

use super::*;
use crate::models::Role;
use crate::models::files;
use crate::models::test_world::{ World , sample };
use crate::models::webhooks; // feature:webhooks

const BIG: u64 = 1 << 30;

fn raw_header( path: &str , kind: tar::EntryType , size: u64 , link: Option<&str> ) -> tar::Header {
    let mut header = tar::Header::new_gnu();
    // Written by hand: `set_path` would refuse a path that climbs.
    header.as_old_mut().name[ ..path.len() ].copy_from_slice( path.as_bytes() );
    header.set_entry_type( kind );
    header.set_size( size );
    header.set_mode( 0o600 );
    if let Some( link ) = link {
        header.as_old_mut().linkname[ ..link.len() ].copy_from_slice( link.as_bytes() );
    }
    header.set_cksum();
    header
}

/// Packs the cases file's entry lists into a gzip'd tar.
fn pack( entries: &[ Value ] ) -> Vec<u8> {
    let mut tar =
        tar::Builder::new( flate2::write::GzEncoder::new( Vec::new() , flate2::Compression::fast() ) );
    for entry in entries {
        let path = entry[ "path" ].as_str().unwrap();
        let text = |value: &Value| value.to_string().replace( "{{app}}" , crate::app_info::SLUG );
        let ( kind , body , link ): ( tar::EntryType , Vec<u8> , Option<&str> ) =
            if let Some( link ) = entry[ "symlink" ].as_str() {
                ( tar::EntryType::Symlink , Vec::new() , Some( link ) )
            } else if entry.get( "dir" ).is_some() {
                ( tar::EntryType::Directory , Vec::new() , None )
            } else if let Some( text_body ) = entry[ "text" ].as_str() {
                ( tar::EntryType::Regular , text_body.as_bytes().to_vec() , None )
            } else if entry.get( "json" ).is_some() {
                ( tar::EntryType::Regular , text( &entry[ "json" ] ).into_bytes() , None )
            } else {
                let lines: Vec<String> = entry[ "jsonl" ]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map( |line| format!( "{}\n" , text( line ) ) )
                    .collect();
                ( tar::EntryType::Regular , lines.concat().into_bytes() , None )
            };
        tar.append( &raw_header( path , kind , body.len() as u64 , link ) , body.as_slice() ).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

fn cases() -> Value {
    serde_json::from_str( include_str!( "../testdata/transfer_cases.json" ) ).expect( "the cases parse" )
}

fn import_bytes(
    world: &World,
    to: &User,
    bytes: Vec<u8>,
    dry_run: bool,
    max: u64,
) -> Result<ImportReply> {
    let admin = world.user( "Admin" , Role::Admin );
    import(
        &world.store,
        &world.places,
        &world.by( &admin ),
        to.id,
        OnNameClash::Suffix,
        dry_run,
        max,
        None,
        Cursor::new( bytes ),
    )
}

fn refusal_of<T: std::fmt::Debug>( result: Result<T> ) -> Refusal {
    crate::errors::as_refusal( &result.unwrap_err() ).expect( "a refusal" ).clone()
}

fn disk_files( world: &World ) -> usize {
    let count = |dir: &std::path::Path| std::fs::read_dir( dir ).map_or( 0 , |entries| entries.count() );
    count( world.places.files.uploads() ) + count( world.places.files.finished() )
}

#[test]
fn the_shared_valid_bundle_imports_and_a_dry_run_writes_nothing() {
    let cases = cases();
    let world = World::new();
    let target = world.user( "Target" , Role::User );
    let bundle = pack( cases[ "valid" ][ "entries" ].as_array().unwrap() );
    let expect = &cases[ "valid" ][ "expect" ];

    let dry = import_bytes( &world , &target , bundle.clone() , true , BIG ).unwrap();
    let part = dry.parts.iter().find( |part| part.name == "files" ).unwrap();
    assert_eq!( ( part.imported , part.merged , part.skipped ) , ( 1 , 0 , 1 ) );
    assert!( world.names_of( &target ).is_empty() );
    assert_eq!( disk_files( &world ) , 0 );

    let reply = import_bytes( &world , &target , bundle , false , BIG ).unwrap();
    let part = reply.parts.iter().find( |part| part.name == "files" ).unwrap();
    assert_eq!(
        ( part.imported , part.merged , part.skipped ),
        (
            expect[ "part" ][ "imported" ].as_u64().unwrap(),
            expect[ "part" ][ "merged" ].as_u64().unwrap(),
            expect[ "part" ][ "skipped" ].as_u64().unwrap()
        )
    );
    let wanted = &expect[ "files" ][ 0 ];
    let got = world.store.read( |tx| files::ready_files( tx , target.id ) ).unwrap();
    assert_eq!( got.len() , 1 );
    assert_eq!( got[ 0 ].name , wanted[ "name" ].as_str().unwrap() );
    assert_eq!( got[ 0 ].media_type , wanted[ "type" ].as_str().unwrap() );
    assert_eq!( got[ 0 ].size , wanted[ "size" ].as_u64().unwrap() );
    assert_eq!( got[ 0 ].created_at , Time::parse( wanted[ "created_at" ].as_str().unwrap() ) );
    assert_ne!( got[ 0 ].id , "f1src" );
    assert_eq!( world.download( &target , &got[ 0 ].id ) , wanted[ "content" ].as_str().unwrap().as_bytes() );
    assert_eq!( disk_files( &world ) , 1 );
}

#[test]
fn the_shared_refused_bundles_are_refused_with_their_status_and_code() {
    let cases = cases();
    for case in cases[ "refused" ].as_array().unwrap() {
        let world = World::new();
        let target = world.user( "Target" , Role::User );
        let bundle = match case[ "raw_text" ].as_str() {
            Some( raw ) => raw.as_bytes().to_vec(),
            None => pack( case[ "entries" ].as_array().unwrap() ),
        };
        let name = case[ "name" ].as_str().unwrap();
        let refusal = refusal_of( import_bytes( &world , &target , bundle , false , BIG ) );
        assert_eq!( refusal.status as u64 , case[ "status" ].as_u64().unwrap() , "{name}" );
        assert_eq!( refusal.sent_code() , case[ "code" ].as_str() , "{name}" );
        assert!( world.names_of( &target ).is_empty() , "{name}" );
        assert_eq!( disk_files( &world ) , 0 , "{name} left bytes behind" );
        if name == "unknown_part" {
            assert!( refusal.message.contains( "zz_unknown_part" ) , "{}" , refusal.message );
        }
    }
}

fn export_bytes( world: &World , from: &User ) -> Vec<u8> {
    let by = world.by( &world.user( "Admin" , Role::Admin ) );
    let prepared = prepare_export( &world.store , &world.places , &by , from.id ).expect( "prepared" );
    let mut out = Vec::new();
    prepared.write_to( &world.store , &world.places , &by , &mut out ).expect( "written" );
    out
}

fn entry_paths( bundle: &[ u8 ] ) -> Vec<String> {
    let mut archive = tar::Archive::new( flate2::read::GzDecoder::new( bundle ) );
    archive
        .entries()
        .unwrap()
        .map( |entry| entry.unwrap().path().unwrap().to_string_lossy().into_owned() )
        .collect()
}

#[test]
fn an_export_is_manifest_then_files_then_parts() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = world.upload( &alice , "a.txt" , b"hello" );
    let bundle = export_bytes( &world , &alice );
    let paths = entry_paths( &bundle );
    assert_eq!(
        paths,
        [
            "manifest.json".to_string(),
            format!( "files/{}" , file.id ),
            "parts/files.jsonl".to_string()
        ]
    );
    let mut archive = tar::Archive::new( flate2::read::GzDecoder::new( bundle.as_slice() ) );
    let mut first = archive.entries().unwrap().next().unwrap().unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string( &mut first , &mut text ).unwrap();
    let manifest: Value = serde_json::from_str( &text ).unwrap();
    assert_eq!(
        ( manifest[ "format" ].as_u64() , manifest[ "app" ].as_str() ),
        ( Some( 1 ) , Some( crate::app_info::SLUG ) )
    );
    assert_eq!( manifest[ "account" ][ "display_name" ] , "Alice" );
    assert!(
        manifest[ "parts" ].as_array().unwrap().contains( &json!( { "name": "files" , "records": 1 } ) )
    );
}

#[test]
fn a_move_carries_files_and_themes_to_another_database() {
    let source = World::new();
    let alice = source.user( "Alice" , Role::User );
    let big = sample( ( files::CHUNK_BYTES * 2 + 17 ) as usize );
    let original = source.upload( &alice , "big.bin" , &big );
    source.upload( &alice , "small.txt" , b"small" );
    source
        .store
        .write( |tx| {
            tx.update::<User>( USERS , alice.id , |user| {
                user.themes = vec![ json!( { "id": "dark" } ) ];
                user.theme_id = "dark".into();
                Ok( () )
            } )
        } )
        .unwrap();
    let bundle = export_bytes( &source , &alice );

    let elsewhere = World::new();
    let target = elsewhere.user( "Alice" , Role::User );
    let reply = import_bytes( &elsewhere , &target , bundle , false , BIG ).unwrap();
    let files_part = reply.parts.iter().find( |part| part.name == "files" ).unwrap();
    assert_eq!( ( files_part.imported , files_part.skipped ) , ( 2 , 0 ) );
    assert_eq!( reply.parts.iter().find( |part| part.name == "themes" ).unwrap().imported , 1 );
    let moved = elsewhere.store.read( |tx| files::ready_files( tx , target.id ) ).unwrap();
    let copy = moved.iter().find( |file| file.name == "big.bin" ).unwrap();
    assert_ne!( copy.id , original.id );
    assert_ne!( copy.key , original.key );
    assert_eq!( elsewhere.download( &target , &copy.id ) , big );
    let now = elsewhere.store.read( |tx| tx.get::<User>( USERS , target.id ) ).unwrap().unwrap();
    assert_eq!( now.theme_id , "dark" );
    // The source is untouched (AUTH-88).
    assert_eq!( source.names_of( &alice ) , [ "big.bin" , "small.txt" ] );
}

#[test]
fn a_file_whose_bytes_are_gone_goes_as_a_record_and_is_skipped_on_import() {
    let source = World::new();
    let alice = source.user( "Alice" , Role::User );
    let lost = source.upload( &alice , "lost.txt" , b"lost" );
    source.upload( &alice , "kept.txt" , b"kept" );
    std::fs::remove_file( source.places.files.finished().join( &lost.id ) ).unwrap();
    let bundle = export_bytes( &source , &alice );
    assert_eq!( entry_paths( &bundle ).iter().filter( |path| path.starts_with( "files/" ) ).count() , 1 );
    let elsewhere = World::new();
    let target = elsewhere.user( "Alice" , Role::User );
    let reply = import_bytes( &elsewhere , &target , bundle , false , BIG ).unwrap();
    let part = reply.parts.iter().find( |part| part.name == "files" ).unwrap();
    assert_eq!( ( part.imported , part.skipped ) , ( 1 , 1 ) );
}

#[test]
fn an_export_fails_rather_than_send_a_piece_that_does_not_open() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = world.upload( &alice , "a.txt" , b"hello" );
    let path = world.places.files.finished().join( &file.id );
    let mut on_disk = std::fs::read( &path ).unwrap();
    on_disk[ 30 ] ^= 1;
    std::fs::write( &path , on_disk ).unwrap();
    let by = world.by( &world.user( "Admin" , Role::Admin ) );
    let prepared = prepare_export( &world.store , &world.places , &by , alice.id ).unwrap();
    let mut out = Vec::new();
    assert!( prepared.write_to( &world.store , &world.places , &by , &mut out ).is_err() );
}

#[test]
fn a_bundle_over_the_cap_is_too_large() {
    let source = World::new();
    let alice = source.user( "Alice" , Role::User );
    source.upload( &alice , "a.bin" , &sample( 50_000 ) );
    let bundle = export_bytes( &source , &alice );
    let elsewhere = World::new();
    let target = elsewhere.user( "Alice" , Role::User );
    let refusal = refusal_of( import_bytes( &elsewhere , &target , bundle.clone() , false , 1000 ) );
    assert_eq!( ( refusal.status , refusal.sent_code() ) , ( 413 , Some( "too_large" ) ) );
    assert_eq!( disk_files( &elsewhere ) , 0 );
    // The cap on what is unpacked holds when the body itself is small.
    let unpacked = refusal_of( import_bytes( &elsewhere , &target , bundle , false , 40_000 ) );
    assert_eq!( unpacked.status , 413 );
}

#[test]
fn the_owner_and_a_missing_account_are_refused_before_any_work() {
    let world = World::new();
    let admin = world.user( "Admin" , Role::Admin );
    let alice = world.user( "Alice" , Role::User );
    world.store.write( |tx| tx.put( crate::db::META , "owner_user_id" , &admin.id ) ).unwrap();
    let by = world.by( &admin );
    assert_eq!(
        refusal_of( prepare_export( &world.store , &world.places , &by , admin.id ).map( |_| () ) ).status,
        409
    );
    assert_eq!(
        refusal_of( prepare_export( &world.store , &world.places , &by , 999 ).map( |_| () ) ).status,
        404
    );
    let junk = import(
        &world.store,
        &world.places,
        &by,
        admin.id,
        OnNameClash::Suffix,
        false,
        BIG,
        None,
        Cursor::new( b"x".to_vec() ),
    );
    assert_eq!( refusal_of( junk ).status , 409 );
    assert!( prepare_export( &world.store , &world.places , &by , alice.id ).is_ok() );
}

#[test]
fn an_import_clash_follows_on_name_clash_with_the_manifests_name() {
    let source = World::new();
    let alice = source.user( "Alice" , Role::User );
    source.upload( &alice , "a.txt" , b"1" );
    let bundle = export_bytes( &source , &alice );
    let elsewhere = World::new();
    let target = elsewhere.user( "Target" , Role::User );
    elsewhere.upload( &target , "a.txt" , b"2" );
    let reply = import_bytes( &elsewhere , &target , bundle , false , BIG ).unwrap();
    assert_eq!( reply.parts.iter().find( |part| part.name == "files" ).unwrap().clashes , [ "a.txt" ] );
    assert_eq!( elsewhere.names_of( &target ) , [ "a (from Alice).txt" , "a.txt" ] );
}

// >>> feature:webhooks
#[test]
fn export_and_import_write_events_and_a_dry_run_sends_none() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    world.upload( &alice , "a.txt" , b"1" );
    let hook_by = crate::models::By::Operator;
    world
        .store
        .write( |tx| {
            webhooks::create(
                tx,
                &webhooks::Settings { allow_private_targets: true , ..Default::default() },
                &hook_by,
                "all",
                "https://a.example.com",
                &[ "*".to_string() ],
            )
        } )
        .unwrap();
    let events = || -> Vec<String> {
        let mut names: Vec<String> = world
            .store
            .read( |tx| tx.list::<webhooks::Delivery>( crate::db::WEBHOOK_DELIVERIES ) )
            .unwrap()
            .into_iter()
            .map( |row| row.event )
            .collect();
        names.sort();
        names
    };
    let bundle = export_bytes( &world , &alice );
    assert_eq!( events().iter().filter( |name| *name == "user.exported" ).count() , 1 );
    let target = world.user( "Target" , Role::User );
    import_bytes( &world , &target , bundle.clone() , true , BIG ).unwrap();
    assert!( !events().iter().any( |name| name == "user.imported" ) );
    import_bytes( &world , &target , bundle , false , BIG ).unwrap();
    assert_eq!( events().iter().filter( |name| *name == "user.imported" ).count() , 1 );
}
// <<< feature:webhooks

// whole-file feature:files
use std::collections::BTreeMap;

use serde_json::json;

use super::*;
use crate::models::test_world::{ World , sample };
use crate::models::{ Role , files };

fn copy( world: &World , to: &User , from: &User , clash: OnNameClash , dry_run: bool ) -> CopyReply {
    copy_data( &world.store , &world.places , &By::Operator , to.id , from.id , clash , dry_run ).expect( "a copy" )
}

#[test]
fn copy_makes_new_files_with_new_keys_and_the_same_bytes() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    let bytes = sample( files::CHUNK_BYTES as usize + 10 );
    let original = world.upload( &alice , "report.pdf" , &bytes );
    let reply = copy( &world , &bob , &alice , OnNameClash::Suffix , false );
    let part = reply.parts.iter().find( |part| part.name == "files" ).expect( "the files part" );
    assert_eq!( ( part.copied , part.skipped ) , ( 1 , 0 ) );
    let copies = world.store.read( |tx| files::ready_files( tx , bob.id ) ).unwrap();
    assert_eq!( copies.len() , 1 );
    assert_ne!( copies[ 0 ].id , original.id );
    assert_ne!( copies[ 0 ].key , original.key );
    assert_eq!( world.download( &bob , &copies[ 0 ].id ) , bytes );
    // Nothing is shared: deleting the original's bytes leaves the copy whole.
    std::fs::remove_file( world.places.files.finished().join( &original.id ) ).unwrap();
    assert_eq!( world.download( &bob , &copies[ 0 ].id ) , bytes );
}

#[test]
fn copy_suffixes_a_clashing_name_before_the_extension() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    world.upload( &alice , "report.pdf" , b"one" );
    world.upload( &bob , "Report.PDF" , b"two" );
    let reply = copy( &world , &bob , &alice , OnNameClash::Suffix , false );
    assert_eq!(
        reply.parts.iter().find( |part| part.name == "files" ).unwrap().clashes,
        vec![ "report.pdf" ]
    );
    copy( &world , &bob , &alice , OnNameClash::Suffix , false );
    assert_eq!(
        world.names_of( &bob ),
        vec![ "Report.PDF" , "report (from Alice 2).pdf" , "report (from Alice).pdf" ]
    );
}

#[test]
fn copy_under_skip_leaves_a_clashing_file_out() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    world.upload( &alice , "a.txt" , b"one" );
    world.upload( &bob , "a.txt" , b"two" );
    let reply = copy( &world , &bob , &alice , OnNameClash::Skip , false );
    let part = reply.parts.iter().find( |part| part.name == "files" ).unwrap();
    assert_eq!( ( part.copied , part.skipped ) , ( 0 , 1 ) );
}

#[test]
fn dry_run_copy_reports_and_writes_nothing() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    world.upload( &alice , "a.txt" , b"one" );
    let reply = copy( &world , &bob , &alice , OnNameClash::Suffix , true );
    assert_eq!( reply.parts.iter().find( |part| part.name == "files" ).unwrap().copied , 1 );
    assert!( world.names_of( &bob ).is_empty() );
    let on_disk = std::fs::read_dir( world.places.files.finished() ).unwrap().count();
    let staged = std::fs::read_dir( world.places.files.uploads() ).map_or( 0 , |dir| dir.count() );
    assert_eq!( ( on_disk , staged ) , ( 1 , 0 ) );
}

#[test]
fn copy_skips_a_file_whose_bytes_are_missing() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    let lost = world.upload( &alice , "lost.txt" , b"gone" );
    world.upload( &alice , "kept.txt" , b"here" );
    std::fs::remove_file( world.places.files.finished().join( &lost.id ) ).unwrap();
    let reply = copy( &world , &bob , &alice , OnNameClash::Suffix , false );
    let part = reply.parts.iter().find( |part| part.name == "files" ).unwrap();
    assert_eq!( ( part.copied , part.skipped ) , ( 1 , 1 ) );
}

#[test]
fn copy_refuses_the_same_account_and_the_owner() {
    let world = World::new();
    let ( admin , bob ) = ( world.user( "Admin" , Role::Admin ) , world.user( "Bob" , Role::User ) );
    world.store.write( |tx| tx.put( crate::db::META , "owner_user_id" , &admin.id ) ).unwrap();
    let by = world.by( &admin );
    let same =
        copy_data( &world.store , &world.places , &by , bob.id , bob.id , OnNameClash::Suffix , false );
    assert_eq!( crate::errors::as_refusal( &same.err().unwrap() ).unwrap().status , 400 );
    let owner =
        copy_data( &world.store , &world.places , &by , bob.id , admin.id , OnNameClash::Suffix , false );
    assert_eq!( crate::errors::as_refusal( &owner.err().unwrap() ).unwrap().status , 409 );
    let missing =
        copy_data( &world.store , &world.places , &by , 999 , bob.id , OnNameClash::Suffix , false );
    assert_eq!( crate::errors::as_refusal( &missing.err().unwrap() ).unwrap().status , 404 );
}

#[test]
fn themes_and_shortcuts_copy_only_to_an_account_with_none() {
    let world = World::new();
    let ( alice , bob , carol ) = (
        world.user( "Alice" , Role::User ),
        world.user( "Bob" , Role::User ),
        world.user( "Carol" , Role::User ),
    );
    world
        .store
        .write( |tx| {
            for id in [ alice.id , carol.id ] {
                tx.update::<User>( USERS , id , |user| {
                    user.themes = vec![ json!( { "id": format!( "t{id}" ) } ) ];
                    user.theme_id = format!( "t{id}" );
                    user.shortcuts = BTreeMap::from( [ ( "save".to_string() , format!( "Ctrl+{id}" ) ) ] );
                    Ok( () )
                } )?;
            }
            Ok( () )
        } )
        .unwrap();
    let reply = copy( &world , &bob , &alice , OnNameClash::Suffix , false );
    let themes = reply.parts.iter().find( |part| part.name == "themes" ).unwrap();
    assert_eq!( themes.copied , 1 );
    let bob_now = world.store.read( |tx| tx.get::<User>( USERS , bob.id ) ).unwrap().unwrap();
    assert_eq!( bob_now.theme_id , format!( "t{}" , alice.id ) );
    // Carol has her own: they are not replaced.
    let reply = copy( &world , &carol , &alice , OnNameClash::Suffix , false );
    assert_eq!( reply.parts.iter().find( |part| part.name == "themes" ).unwrap().skipped , 1 );
    let carol_now = world.store.read( |tx| tx.get::<User>( USERS , carol.id ) ).unwrap().unwrap();
    assert_eq!( carol_now.theme_id , format!( "t{}" , carol.id ) );
}

#[test]
fn suffix_is_cut_to_the_limit_and_numbered() {
    let taken: HashSet<String> = [ "abcdefgh (from al)".to_string() ].into();
    assert_eq!( suffixed( "abcdefgh" , "Al" , &taken , 18 , false , false ) , "abcdef (from Al 2)" );
    assert_eq!( suffixed( "a.txt" , "Al" , &HashSet::new() , 255 , true , true ) , "a (from Al).txt" );
    assert_eq!( suffixed( ".env" , "Al" , &HashSet::new() , 255 , true , true ) , ".env (from Al)" );
}

#[test]
fn left_removes_the_account_files_and_their_bytes() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = world.upload( &alice , "a.txt" , b"one" );
    world.store.write( |tx| left( tx , &world.places , &alice ) ).unwrap();
    assert!( world.store.read( |tx| files::ready_files( tx , alice.id ) ).unwrap().is_empty() );
    assert!( !world.places.files.finished().join( &file.id ).exists() );
}

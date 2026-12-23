// whole-file feature:files
use serde_json::json;

use super::*;
use crate::db::IP_NAMES;
use crate::models::Role;
use crate::models::test_world::World;
use crate::models::{ files , user_data::Part };

fn pair( world: &World , two_way: bool , clash: OnNameClash ) -> ( User , User , Mirror ) {
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    let by = By::Operator;
    let mirror = create( &world.store , &world.places , &by , alice.id , bob.id , two_way , clash )
        .expect( "a mirror" );
    ( alice , bob , mirror )
}

fn sync_now( world: &World , id: u64 ) -> Mirror {
    sync( &world.store , &world.places , id ).expect( "a sync" )
}

fn files_report( mirror: &Mirror ) -> ( u64 , u64 , u64 , u64 , u64 ) {
    let row = mirror.last_report.iter().find( |row| row.name == "files" ).expect( "a files row" );
    ( row.copied , row.updated , row.deleted , row.conflicts , row.skipped )
}

fn all_files( world: &World , user: &User ) -> Vec<files::File> {
    let mut rows: Vec<files::File> = world
        .store
        .read( |tx| tx.list::<files::File>( crate::db::FILES ) )
        .unwrap()
        .into_iter()
        .filter( |file| file.user_id == user.id && file.deleted_at.is_none() )
        .collect();
    rows.sort_by( |a , b| a.name.cmp( &b.name ) );
    rows
}

fn rename( world: &World , user: &User , id: &str , name: &str ) {
    world
        .store
        .write( |tx| files::rename( tx , files::Scope::Owner( user.id ) , id , name , None ) )
        .unwrap();
}

#[test]
fn the_first_sync_copies_files_and_the_next_changes_nothing() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    let bytes = b"hello mirror".to_vec();
    world.upload( &alice , "a.txt" , &bytes );
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        false,
        OnNameClash::Suffix,
    )
    .unwrap();
    assert_eq!( files_report( &mirror ) , ( 1 , 0 , 0 , 0 , 0 ) );
    let copies = all_files( &world , &bob );
    assert_eq!( copies.len() , 1 );
    assert_eq!( world.download( &bob , &copies[ 0 ].id ) , bytes );
    assert_eq!( files_report( &sync_now( &world , mirror.id ) ) , ( 0 , 0 , 0 , 0 , 0 ) );
    let mentioned: Vec<&str> = mirror.not_mirrored.iter().map( |row| row.name.as_str() ).collect();
    assert_eq!( mentioned , [ "themes" , "shortcuts" ] );
}

#[test]
fn a_clashing_name_is_suffixed_and_skip_tries_again_next_sync() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    world.upload( &alice , "a.txt" , b"1" );
    world.upload( &bob , "a.txt" , b"2" );
    let by = By::Operator;
    let merged =
        create( &world.store , &world.places , &by , alice.id , bob.id , false , OnNameClash::Merge )
            .unwrap();
    assert_eq!( files_report( &merged ) , ( 1 , 0 , 0 , 0 , 0 ) );
    assert!( all_files( &world , &bob ).iter().any( |file| file.name == "a (from Alice).txt" ) );
    let ( carol , dave ) = ( world.user( "Carol" , Role::User ) , world.user( "Dave" , Role::User ) );
    world.upload( &carol , "c.txt" , b"1" );
    world.upload( &dave , "c.txt" , b"2" );
    let skipped = create(
        &world.store,
        &world.places,
        &By::Operator,
        carol.id,
        dave.id,
        false,
        OnNameClash::Skip,
    )
    .unwrap();
    assert_eq!( files_report( &skipped ) , ( 0 , 0 , 0 , 0 , 1 ) );
    assert_eq!( files_report( &sync_now( &world , skipped.id ) ).4 , 1 );
}

#[test]
fn an_original_renamed_renames_the_copy_but_a_copy_keeps_its_own_name_otherwise() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    let original = world.upload( &alice , "a.txt" , b"1" );
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        false,
        OnNameClash::Suffix,
    )
    .unwrap();
    let copy = all_files( &world , &bob ).remove( 0 );
    // The target renames its copy: it stays.
    rename( &world , &bob , &copy.id , "mine.txt" );
    sync_now( &world , mirror.id );
    assert_eq!( all_files( &world , &bob )[ 0 ].name , "mine.txt" );
    // The original is renamed: the copy follows.
    rename( &world , &alice , &original.id , "b.txt" );
    let after = sync_now( &world , mirror.id );
    assert_eq!( files_report( &after ).1 , 1 );
    assert_eq!( all_files( &world , &bob )[ 0 ].name , "b.txt" );
}

#[test]
fn a_soft_delete_and_a_restore_travel_as_changes() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    let original = world.upload( &alice , "a.txt" , b"1" );
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        false,
        OnNameClash::Suffix,
    )
    .unwrap();
    let by = By::Operator;
    world
        .store
        .write( |tx| files::delete( tx , files::Scope::Owner( alice.id ) , &by , &original.id ) )
        .unwrap();
    assert_eq!( files_report( &sync_now( &world , mirror.id ) ).1 , 1 );
    assert!( all_files( &world , &bob ).is_empty() );
    let settings = files::Settings::default();
    world
        .store
        .write( |tx| files::restore( tx , &settings , files::Scope::Owner( alice.id ) , &by , &original.id ) )
        .unwrap();
    sync_now( &world , mirror.id );
    assert_eq!( all_files( &world , &bob ).len() , 1 );
}

#[test]
fn a_record_removed_from_the_original_removes_the_copy_and_its_bytes() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    let original = world.upload( &alice , "a.txt" , b"1" );
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        false,
        OnNameClash::Suffix,
    )
    .unwrap();
    let copy = all_files( &world , &bob ).remove( 0 );
    world.store.write( |tx| tx.delete( crate::db::FILES , original.id.as_str() ) ).unwrap();
    assert_eq!( files_report( &sync_now( &world , mirror.id ) ).2 , 1 );
    assert!( all_files( &world , &bob ).is_empty() );
    assert!( !world.places.files.finished().join( &copy.id ).exists() );
}

#[test]
fn a_copy_the_target_deletes_stays_deleted_one_way() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    world.upload( &alice , "a.txt" , b"1" );
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        false,
        OnNameClash::Suffix,
    )
    .unwrap();
    let copy = all_files( &world , &bob ).remove( 0 );
    world.store.write( |tx| tx.delete( crate::db::FILES , copy.id.as_str() ) ).unwrap();
    assert_eq!( files_report( &sync_now( &world , mirror.id ) ) , ( 0 , 0 , 0 , 0 , 0 ) );
    assert!( all_files( &world , &bob ).is_empty() );
    assert_eq!( all_files( &world , &alice ).len() , 1 );
}

#[test]
fn mirrors_neither_chain_nor_loop() {
    let world = World::new();
    let ( alice , bob , carol ) = (
        world.user( "Alice" , Role::User ),
        world.user( "Bob" , Role::User ),
        world.user( "Carol" , Role::User ),
    );
    world.upload( &alice , "from-alice.txt" , b"1" );
    world.upload( &bob , "from-bob.txt" , b"2" );
    let by = By::Operator;
    let first =
        create( &world.store , &world.places , &by , alice.id , bob.id , false , OnNameClash::Suffix )
            .unwrap();
    let second =
        create( &world.store , &world.places , &by , bob.id , carol.id , false , OnNameClash::Suffix )
            .unwrap();
    // Carol gets Bob's own file, not the copy Alice's mirror made in Bob's account.
    let carol_names: Vec<String> =
        all_files( &world , &carol ).into_iter().map( |file| file.name ).collect();
    assert_eq!( carol_names , [ "from-bob.txt" ] );
    assert_eq!( files_report( &sync_now( &world , first.id ) ).0 , 0 );
    assert_eq!( files_report( &sync_now( &world , second.id ) ).0 , 0 );
}

#[test]
fn two_way_mirrors_copy_back_and_pass_changes_both_ways() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    let from_alice = world.upload( &alice , "a.txt" , b"1" );
    let from_bob = world.upload( &bob , "b.txt" , b"2" );
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        true,
        OnNameClash::Suffix,
    )
    .unwrap();
    assert_eq!( files_report( &mirror ).0 , 2 );
    assert_eq!( all_files( &world , &alice ).len() , 2 );
    assert_eq!( all_files( &world , &bob ).len() , 2 );
    // A change on the copy side goes back to the original.
    let copy_of_alice =
        all_files( &world , &bob ).into_iter().find( |file| file.id != from_bob.id ).unwrap();
    rename( &world , &bob , &copy_of_alice.id , "renamed-by-bob.txt" );
    sync_now( &world , mirror.id );
    let names: Vec<String> = all_files( &world , &alice ).into_iter().map( |file| file.name ).collect();
    assert!( names.contains( &"renamed-by-bob.txt".to_string() ) , "{names:?}" );
    // A delete on either side deletes the other.
    world.store.write( |tx| tx.delete( crate::db::FILES , from_alice.id.as_str() ) ).unwrap();
    let after = sync_now( &world , mirror.id );
    assert_eq!( files_report( &after ).2 , 1 );
    assert_eq!( all_files( &world , &bob ).len() , 1 );
}

#[test]
fn a_change_on_both_sides_is_a_conflict_and_the_later_one_wins() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    let original = world.upload( &alice , "a.txt" , b"1" );
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        true,
        OnNameClash::Suffix,
    )
    .unwrap();
    let copy = all_files( &world , &bob ).remove( 0 );
    // The later change wins; on a tie the original does.
    rename( &world , &bob , &copy.id , "bob-loses.txt" );
    rename( &world , &alice , &original.id , "alice-wins.txt" );
    let after = sync_now( &world , mirror.id );
    assert_eq!( files_report( &after ).3 , 1 );
    assert_eq!( all_files( &world , &bob )[ 0 ].name , "alice-wins.txt" );
}

#[test]
fn a_file_whose_bytes_are_missing_is_skipped_and_tried_again() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    let original = world.upload( &alice , "a.txt" , b"1" );
    let path = world.places.files.finished().join( &original.id );
    let saved = std::fs::read( &path ).unwrap();
    std::fs::remove_file( &path ).unwrap();
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        false,
        OnNameClash::Suffix,
    )
    .unwrap();
    assert_eq!( files_report( &mirror ) , ( 0 , 0 , 0 , 0 , 1 ) );
    std::fs::write( &path , saved ).unwrap();
    assert_eq!( files_report( &sync_now( &world , mirror.id ) ).0 , 1 );
}

#[test]
fn creating_refuses_a_second_mirror_the_same_account_and_the_owner() {
    let world = World::new();
    let ( alice , bob , _mirror ) = pair( &world , false , OnNameClash::Suffix );
    let by = By::Operator;
    let again =
        create( &world.store , &world.places , &by , bob.id , alice.id , false , OnNameClash::Suffix );
    assert_eq!( crate::errors::as_refusal( &again.err().unwrap() ).unwrap().status , 409 );
    let same =
        create( &world.store , &world.places , &by , alice.id , alice.id , false , OnNameClash::Suffix );
    assert_eq!( crate::errors::as_refusal( &same.err().unwrap() ).unwrap().status , 400 );
    world.store.write( |tx| tx.put( crate::db::META , "owner_user_id" , &alice.id ) ).unwrap();
    let carol = world.user( "Carol" , Role::User );
    let owner =
        create( &world.store , &world.places , &by , alice.id , carol.id , false , OnNameClash::Suffix );
    assert_eq!( crate::errors::as_refusal( &owner.err().unwrap() ).unwrap().status , 409 );
}

#[test]
fn deleting_a_mirror_keeps_its_copies_unless_asked_to_remove_them() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    world.upload( &alice , "a.txt" , b"1" );
    let by = By::Operator;
    let keep =
        create( &world.store , &world.places , &by , alice.id , bob.id , false , OnNameClash::Suffix )
            .unwrap();
    let kept = world.store.write( |tx| delete( tx , &world.places , &by , keep.id , false ) ).unwrap();
    assert_eq!( ( kept , all_files( &world , &bob ).len() ) , ( 0 , 1 ) );
    assert!( world.store.read( |tx| list( tx , None ) ).unwrap().is_empty() );
    let ( carol , dave ) = ( world.user( "Carol" , Role::User ) , world.user( "Dave" , Role::User ) );
    world.upload( &carol , "c.txt" , b"1" );
    let remove =
        create( &world.store , &world.places , &by , carol.id , dave.id , false , OnNameClash::Suffix )
            .unwrap();
    let copy = all_files( &world , &dave ).remove( 0 );
    let removed = world.store.write( |tx| delete( tx , &world.places , &by , remove.id , true ) ).unwrap();
    assert_eq!( removed , 1 );
    assert!( all_files( &world , &dave ).is_empty() );
    assert!( !world.places.files.finished().join( &copy.id ).exists() );
    assert_eq!( all_files( &world , &carol ).len() , 1 );
}

#[test]
fn an_account_deleted_takes_its_mirrors_and_leaves_the_copies() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    world.upload( &alice , "a.txt" , b"1" );
    create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        false,
        OnNameClash::Suffix,
    )
    .unwrap();
    world.store.write( |tx| crate::models::users::delete( tx , &By::Operator , alice.id ) ).unwrap();
    assert!( world.store.read( |tx| list( tx , Some( bob.id ) ) ).unwrap().is_empty() );
    assert_eq!( all_files( &world , &bob ).len() , 1 );
}

#[test]
fn a_failed_sync_changes_nothing_and_keeps_its_error() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    world.upload( &alice , "a.txt" , b"1" );
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        false,
        OnNameClash::Suffix,
    )
    .unwrap();
    world.upload( &alice , "b.txt" , b"2" );
    world.store.write( |tx| tx.delete( crate::db::USERS , bob.id ) ).unwrap();
    let failed = sync_now( &world , mirror.id );
    assert_eq!( failed.last_error , "no such user" );
    assert_eq!( all_files( &world , &alice ).len() , 2 );
    assert_eq!( world.store.read( |tx| get( tx , mirror.id ) ).unwrap().last_error , "no such user" );
}

#[test]
fn a_part_of_the_common_case_is_mirrored_with_no_more_code() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bob = world.user( "Bob" , Role::User );
    let note = |id: &str , owner: u64 , name: &str , text: &str| json!( { "id": id , "user_id": owner , "name": name , "text": text } );
    world.store.write( |tx| tx.put( IP_NAMES , "n1" , &note( "n1" , alice.id , "todo" , "milk" ) ) ).unwrap();
    let mirror = create(
        &world.store,
        &world.places,
        &By::Operator,
        alice.id,
        bob.id,
        false,
        OnNameClash::Suffix,
    )
    .unwrap();
    let report = mirror.last_report.iter().find( |row| row.name == "test_notes" ).unwrap();
    assert_eq!( report.copied , 1 );
    let copies: Vec<Value> = world.store.read( |tx| tx.list::<Value>( IP_NAMES ) ).unwrap();
    let copy = copies.iter().find( |row| row[ "user_id" ] == bob.id ).unwrap().clone();
    assert_eq!( ( copy[ "name" ].as_str() , copy[ "text" ].as_str() ) , ( Some( "todo" ) , Some( "milk" ) ) );
    world.store.write( |tx| tx.put( IP_NAMES , "n1" , &note( "n1" , alice.id , "todo" , "bread" ) ) ).unwrap();
    sync_now( &world , mirror.id );
    let id = copy[ "id" ].as_str().unwrap().to_string();
    let changed = world.store.read( |tx| tx.get::<Value>( IP_NAMES , id.as_str() ) ).unwrap().unwrap();
    assert_eq!( changed[ "text" ] , "bread" );
    world.store.write( |tx| tx.delete( IP_NAMES , "n1" ) ).unwrap();
    sync_now( &world , mirror.id );
    assert!( world.store.read( |tx| tx.get::<Value>( IP_NAMES , id.as_str() ) ).unwrap().is_none() );
    let _ = Part::records( "unused" , IP_NAMES , 5 );
}

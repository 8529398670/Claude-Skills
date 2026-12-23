// whole-file feature:files
use super::*;
use crate::models::Role;
use crate::models::test_world::{ World , sample };

fn settings() -> Settings {
    Settings::default()
}

fn start( world: &World , user: &User , name: &str , size: u64 ) -> Result<File> {
    world.store.write( |tx| super::start( tx , &settings() , user.id , name , size , "text/plain" ) )
}

fn status( result: Result<impl std::fmt::Debug> ) -> ( u16 , String ) {
    let err = result.expect_err( "a refusal" );
    let refusal = crate::errors::as_refusal( &err ).expect( "a refusal" );
    ( refusal.status , refusal.message.clone() )
}

fn piece( world: &World , user: &User , id: &str , index: u64 , body: &[ u8 ] ) -> Result<u64> {
    write_piece( &world.store , &world.places.files , user.id , id , index , body )
}

#[test]
fn names_are_cut_to_what_follows_the_last_slash() {
    assert_eq!( clean_name( "C:\\docs\\a/b\\ report .pdf " ) , "report .pdf" );
    assert_eq!( clean_name( "a\u{0}b\u{FFFD}c\n.txt" ) , "abc.txt" );
    assert_eq!( clean_name( "dir/" ) , "" );
}

#[test]
fn start_checks_the_name_the_size_and_the_quota() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    assert_eq!(
        status( start( &world , &alice , "  / " , 1 ) ),
        ( 400 , "a file needs a name and a size".into() )
    );
    assert_eq!( status( start( &world , &alice , &"x".repeat( 256 ) , 1 ) ).0 , 400 );
    assert_eq!(
        status( start( &world , &alice , "big" , settings().max_file_bytes + 1 ) ).1,
        "file_too_large"
    );
    let tight = Settings { quota_bytes_per_user: 10 , ..settings() };
    let run = |size| world.store.write( |tx| super::start( tx , &tight , alice.id , "a" , size , "" ) );
    run( 6 ).unwrap();
    assert_eq!( status( run( 5 ) ).1 , "file_quota" );
    run( 4 ).unwrap(); // used + size equal to the quota passes
}

#[test]
fn start_answers_chunks_and_never_the_key() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let size = CHUNK_BYTES * 2;
    let file = start( &world , &alice , "a.bin" , size ).unwrap();
    assert_eq!( ( file.chunks , file.received , file.state ) , ( 2 , 0 , State::Uploading ) );
    assert_eq!( file.id.len() , 16 );
    let shown = serde_json::to_value( file.view() ).unwrap();
    assert!( shown.get( "key" ).is_none() );
    assert_eq!( chunks_for( 0 ) , 0 );
    assert_eq!( piece_len( size + 5 , 2 ) , 5 );
}

#[test]
fn a_file_uploads_and_downloads_whole() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bytes = sample( ( CHUNK_BYTES * 2 + 123 ) as usize );
    let file = world.upload( &alice , "data.bin" , &bytes );
    assert_eq!( file.state , State::Ready );
    let on_disk = std::fs::metadata( world.places.files.finished().join( &file.id ) ).unwrap().len();
    assert_eq!( on_disk , bytes.len() as u64 + 3 * 40 );
    assert!( !world.places.files.uploads().join( &file.id ).exists() );
    assert_eq!( world.download( &alice , &file.id ) , bytes );
}

#[test]
fn an_empty_file_uploads_and_downloads() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = world.upload( &alice , "empty" , b"" );
    assert_eq!( file.chunks , 0 );
    assert!( world.download( &alice , &file.id ).is_empty() );
}

#[test]
fn an_exact_multiple_of_the_piece_size_ends_on_a_full_piece() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bytes = sample( CHUNK_BYTES as usize );
    let file = world.upload( &alice , "exact" , &bytes );
    assert_eq!( file.chunks , 1 );
    assert_eq!( world.download( &alice , &file.id ) , bytes );
}

#[test]
fn pieces_must_come_in_order_and_be_the_right_size() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let size = CHUNK_BYTES + 10;
    let file = start( &world , &alice , "a" , size ).unwrap();
    let whole = vec![ 1; CHUNK_BYTES as usize ];
    // Not the next piece: the answer says where to go on (FILE-7 step 2).
    let err = piece( &world , &alice , &file.id , 1 , &[ 0; 10 ] ).unwrap_err();
    let refusal = crate::errors::as_refusal( &err ).unwrap();
    assert_eq!( ( refusal.status , refusal.message.as_str() ) , ( 409 , "that is not the next piece" ) );
    assert_eq!( refusal.extra[ "received" ] , 0 );
    assert_eq!(
        status( piece( &world , &alice , &file.id , 0 , &whole[ ..5 ] ) ),
        ( 400 , "that piece is the wrong size".into() )
    );
    assert_eq!( piece( &world , &alice , &file.id , 0 , &whole ).unwrap() , 1 );
    // A retry of a piece that arrived gets the same answer.
    assert_eq!( status( piece( &world , &alice , &file.id , 0 , &whole ) ).0 , 409 );
    assert_eq!( piece( &world , &alice , &file.id , 1 , &[ 2; 10 ] ).unwrap() , 2 );
    assert_eq!( status( piece( &world , &alice , &file.id , 2 , &[] ) ) , ( 400 , "bad piece number".into() ) );
}

#[test]
fn a_piece_for_someone_elses_file_is_not_found() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    let file = start( &world , &alice , "a" , 3 ).unwrap();
    assert_eq!( status( piece( &world , &bob , &file.id , 0 , b"abc" ) ) , ( 404 , "no such file".into() ) );
}

#[test]
fn finish_is_idempotent_and_needs_every_piece() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let by = world.by( &alice );
    let file = start( &world , &alice , "a" , CHUNK_BYTES + 1 ).unwrap();
    piece( &world , &alice , &file.id , 0 , &vec![ 0; CHUNK_BYTES as usize ] ).unwrap();
    let err = finish( &world.store , &world.places.files , &by , &file.id ).unwrap_err();
    let refusal = crate::errors::as_refusal( &err ).unwrap();
    assert_eq!( ( refusal.status , refusal.extra[ "received" ].as_u64() ) , ( 409 , Some( 1 ) ) );
    piece( &world , &alice , &file.id , 1 , &[ 7 ] ).unwrap();
    let first = finish( &world.store , &world.places.files , &by , &file.id ).unwrap();
    let again = finish( &world.store , &world.places.files , &by , &file.id ).unwrap();
    assert_eq!( ( first.state , again.state ) , ( State::Ready , State::Ready ) );
}

#[test]
fn finish_after_a_crash_between_the_move_and_the_record_goes_on() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = start( &world , &alice , "a" , 3 ).unwrap();
    piece( &world , &alice , &file.id , 0 , b"abc" ).unwrap();
    world.places.files.create().unwrap();
    std::fs::rename(
        world.places.files.uploads().join( &file.id ),
        world.places.files.finished().join( &file.id ),
    )
    .unwrap();
    let done = finish( &world.store , &world.places.files , &world.by( &alice ) , &file.id ).unwrap();
    assert_eq!( done.state , State::Ready );
    assert_eq!( world.download( &alice , &file.id ) , b"abc" );
}

#[test]
fn a_cut_off_upload_is_lost_not_finished() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = start( &world , &alice , "a" , 3 ).unwrap();
    piece( &world , &alice , &file.id , 0 , b"abc" ).unwrap();
    let path = world.places.files.uploads().join( &file.id );
    let data = std::fs::OpenOptions::new().write( true ).open( &path ).unwrap();
    data.set_len( 10 ).unwrap();
    let lost = finish( &world.store , &world.places.files , &world.by( &alice ) , &file.id );
    assert_eq!( status( lost ) , ( 404 , "upload_lost".into() ) );
}

#[test]
fn a_piece_after_lost_pieces_fails_instead_of_leaving_a_hole() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = start( &world , &alice , "a" , CHUNK_BYTES * 2 ).unwrap();
    piece( &world , &alice , &file.id , 0 , &vec![ 0; CHUNK_BYTES as usize ] ).unwrap();
    std::fs::remove_file( world.places.files.uploads().join( &file.id ) ).unwrap();
    let next = piece( &world , &alice , &file.id , 1 , &vec![ 0; CHUNK_BYTES as usize ] );
    assert_eq!( status( next ) , ( 404 , "upload_lost".into() ) );
}

#[test]
fn one_request_at_a_time_writes_an_upload() {
    let held = UploadLock::take( "same-id" ).unwrap();
    assert_eq!(
        status( UploadLock::take( "same-id" ).map( |_| () ) ),
        ( 409 , "another request is writing this upload".into() )
    );
    drop( held );
    UploadLock::take( "same-id" ).unwrap();
}

#[test]
fn a_changed_byte_ends_the_download_short() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let bytes = sample( ( CHUNK_BYTES + 50 ) as usize );
    let file = world.upload( &alice , "a" , &bytes );
    let path = world.places.files.finished().join( &file.id );
    let mut on_disk = std::fs::read( &path ).unwrap();
    let last = on_disk.len() - 1;
    on_disk[ last ] ^= 1;
    std::fs::write( &path , on_disk ).unwrap();
    let mut download =
        open_download( &world.store , &world.places.files , Scope::Owner( alice.id ) , &file.id ).unwrap();
    let mut got = Vec::new();
    assert!( download.reader.read_to_end( &mut got ).is_err() );
    // The first piece was whole and verified; nothing of the bad one was given.
    assert_eq!( got.len() , CHUNK_BYTES as usize );
}

#[test]
fn pieces_swapped_between_places_do_not_open() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = world.upload( &alice , "a" , &sample( ( CHUNK_BYTES * 2 ) as usize ) );
    let path = world.places.files.finished().join( &file.id );
    let on_disk = std::fs::read( &path ).unwrap();
    let ( first , second ) = on_disk.split_at( SEALED_CHUNK as usize );
    std::fs::write( &path , [ second , first ].concat() ).unwrap();
    let mut download =
        open_download( &world.store , &world.places.files , Scope::Owner( alice.id ) , &file.id ).unwrap();
    assert!( download.reader.read_to_end( &mut Vec::new() ).is_err() );
}

#[test]
fn a_file_with_missing_or_wrong_sized_data_is_not_found() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = world.upload( &alice , "a" , b"hello" );
    let path = world.places.files.finished().join( &file.id );
    std::fs::OpenOptions::new().write( true ).open( &path ).unwrap().set_len( 3 ).unwrap();
    let opened = open_download( &world.store , &world.places.files , Scope::Owner( alice.id ) , &file.id );
    assert_eq!( status( opened.map( |_| () ) ) , ( 404 , "no such file".into() ) );
}

#[test]
fn another_account_cannot_open_a_file_but_an_admin_scope_can() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    let file = world.upload( &alice , "a" , b"secret" );
    let denied = open_download( &world.store , &world.places.files , Scope::Owner( bob.id ) , &file.id );
    assert_eq!( status( denied.map( |_| () ) ).0 , 404 );
    let opened = open_download( &world.store , &world.places.files , Scope::Admin , &file.id );
    assert!( opened.is_ok() );
}

#[test]
fn lists_show_only_ready_files_and_filter_sort_and_page() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob Builder" , Role::User ) );
    world.upload( &alice , "b.txt" , b"22" );
    world.upload( &alice , "a.txt" , b"1" );
    world.upload( &bob , "c.txt" , b"333" );
    start( &world , &alice , "still-arriving" , 5 ).unwrap();
    let query = |q: &str , sort , descending , limit , offset| ListQuery {
        q: q.into(),
        sort,
        descending,
        limit,
        offset,
    };
    let mine = world
        .store
        .read( |tx| list( tx , Scope::Owner( alice.id ) , &query( "" , Some( SortBy::Name ) , false , 200 , 0 ) ) )
        .unwrap();
    let names: Vec<&str> = mine.rows.iter().map( |row| row.file.name.as_str() ).collect();
    assert_eq!( names , [ "a.txt" , "b.txt" ] );
    let by_size = world
        .store
        .read( |tx| list( tx , Scope::Admin , &query( "" , Some( SortBy::Size ) , true , 2 , 0 ) ) )
        .unwrap();
    assert_eq!(
        ( by_size.total , by_size.next , by_size.rows[ 0 ].file.name.as_str() ),
        ( 3 , Some( 2 ) , "c.txt" )
    );
    // The admin list searches the owner's name too.
    let builder = world
        .store
        .read( |tx| list( tx , Scope::Admin , &query( "BUILDER" , None , false , 200 , 0 ) ) )
        .unwrap();
    assert_eq!( ( builder.rows.len() , builder.rows[ 0 ].user_name.as_str() ) , ( 1 , "Bob Builder" ) );
    let own_only = world
        .store
        .read( |tx| list( tx , Scope::Owner( alice.id ) , &query( "builder" , None , false , 200 , 0 ) ) )
        .unwrap();
    assert!( own_only.rows.is_empty() );
}

#[test]
fn rename_cleans_and_honours_expect() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = world.upload( &alice , "old.txt" , b"x" );
    let rename = |name: &str , expect: Option<&str>| {
        world.store.write( |tx| super::rename( tx , Scope::Owner( alice.id ) , &file.id , name , expect ) )
    };
    assert_eq!( rename( "../new.txt" , Some( "old.txt" ) ).unwrap() , "new.txt" );
    let stale = rename( "again.txt" , Some( "old.txt" ) ).unwrap_err();
    let refusal = crate::errors::as_refusal( &stale ).unwrap();
    assert_eq!( ( refusal.status , refusal.extra[ "name" ].as_str() ) , ( 409 , Some( "new.txt" ) ) );
    assert_eq!( status( rename( "/" , None ) ) , ( 400 , "a file name must be 1-255 bytes".into() ) );
    let arriving = start( &world , &alice , "up" , 5 ).unwrap();
    let uploading =
        world.store.write( |tx| super::rename( tx , Scope::Owner( alice.id ) , &arriving.id , "x" , None ) );
    assert_eq!( status( uploading ).0 , 404 );
}

#[test]
fn delete_hides_the_file_and_frees_the_quota_until_restored() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let by = world.by( &alice );
    let file = world.upload( &alice , "a" , b"12345" );
    let used = || world.store.read( |tx| used_bytes( tx , alice.id ) ).unwrap();
    assert_eq!( used() , 5 );
    world.store.write( |tx| delete( tx , Scope::Owner( alice.id ) , &by , &file.id ) ).unwrap();
    assert_eq!( used() , 0 );
    let twice = world.store.write( |tx| delete( tx , Scope::Owner( alice.id ) , &by , &file.id ) );
    assert_eq!( status( twice ).0 , 404 );
    let found = world.store.read( |tx| find( tx , Scope::Owner( alice.id ) , &file.id ).map( |_| () ) );
    assert_eq!( status( found ).0 , 404 );
    let back = world
        .store
        .write( |tx| restore( tx , &settings() , Scope::Owner( alice.id ) , &by , &file.id ) )
        .unwrap();
    assert!( !back.is_deleted() );
    assert_eq!( used() , 5 );
}

#[test]
fn an_upload_still_arriving_can_be_deleted() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = start( &world , &alice , "a" , 5 ).unwrap();
    world
        .store
        .write( |tx| delete( tx , Scope::Owner( alice.id ) , &world.by( &alice ) , &file.id ) )
        .unwrap();
}

#[test]
fn restore_follows_the_rules_in_order() {
    let world = World::new();
    let ( alice , bob , admin ) = (
        world.user( "Alice" , Role::User ),
        world.user( "Bob" , Role::User ),
        world.user( "Admin" , Role::Admin ),
    );
    let file = world.upload( &alice , "a" , b"12345" );
    let restore_as = |scope: Scope , by: &By , tight: u64| {
        let limits = Settings { quota_bytes_per_user: tight , ..settings() };
        world.store.write( |tx| restore( tx , &limits , scope , by , &file.id ) )
    };
    // Not deleted yet.
    assert_eq!(
        status( restore_as( Scope::Owner( alice.id ) , &world.by( &alice ) , 100 ) ),
        ( 404 , "it is not there to restore".into() )
    );
    world
        .store
        .write( |tx| delete( tx , Scope::Owner( alice.id ) , &world.by( &alice ) , &file.id ) )
        .unwrap();
    // Someone else's file on the own route reads as not there.
    assert_eq!(
        status( restore_as( Scope::Owner( bob.id ) , &world.by( &bob ) , 100 ) ),
        ( 404 , "it is not there to restore".into() )
    );
    // The quota is checked again.
    assert_eq!( status( restore_as( Scope::Owner( alice.id ) , &world.by( &alice ) , 4 ) ).1 , "file_quota" );
    // An admin may put it back; it is exactly what it was.
    let back = restore_as( Scope::Admin , &world.by( &admin ) , 100 ).unwrap();
    assert_eq!( ( back.name.as_str() , back.size , back.deleted_by ) , ( "a" , 5 , 0 ) );
}

#[test]
fn a_user_cannot_restore_what_an_admin_deleted_and_the_window_ends() {
    let world = World::new();
    let ( alice , admin ) = ( world.user( "Alice" , Role::User ) , world.user( "Admin" , Role::Admin ) );
    let file = world.upload( &alice , "a" , b"1" );
    world.store.write( |tx| delete( tx , Scope::Admin , &world.by( &admin ) , &file.id ) ).unwrap();
    let own = world
        .store
        .write( |tx| restore( tx , &settings() , Scope::Owner( alice.id ) , &world.by( &alice ) , &file.id ) );
    assert_eq!( status( own ).0 , 403 );
    world
        .store
        .write( |tx| {
            tx.update::<File>( FILES , &file.id , |file| {
                file.deleted_at = Some( Time::now().plus_seconds( -601 ) );
                Ok( () )
            } )
        } )
        .unwrap();
    let late =
        world.store.write( |tx| restore( tx , &settings() , Scope::Admin , &world.by( &admin ) , &file.id ) );
    assert_eq!( status( late ).0 , 409 );
}

fn age_file( path: &Path , seconds: u64 ) {
    let when = std::time::SystemTime::now() - std::time::Duration::from_secs( seconds );
    fs::File::options().write( true ).open( path ).unwrap().set_modified( when ).unwrap();
}

#[test]
fn the_sweep_removes_records_then_bytes_then_strays() {
    let world = World::new();
    let ( alice , bob ) = ( world.user( "Alice" , Role::User ) , world.user( "Bob" , Role::User ) );
    let dirs = &world.places.files;
    let kept = world.upload( &alice , "kept" , b"k" );
    let deleted_long_ago = world.upload( &alice , "old" , b"o" );
    let deleted_just_now = world.upload( &alice , "new" , b"n" );
    let orphan = world.upload( &bob , "orphan" , b"b" );
    let abandoned = start( &world , &alice , "abandoned" , 3 ).unwrap();
    piece( &world , &alice , &abandoned.id , 0 , b"abc" ).unwrap();
    let fresh = start( &world , &alice , "fresh" , 3 ).unwrap();
    piece( &world , &alice , &fresh.id , 0 , b"abc" ).unwrap();
    world
        .store
        .write( |tx| {
            tx.update::<File>( FILES , &deleted_long_ago.id , |file| {
                file.deleted_at = Some( Time::now().plus_seconds( -700 ) );
                Ok( () )
            } )?;
            tx.update::<File>( FILES , &deleted_just_now.id , |file| {
                file.deleted_at = Some( Time::now() );
                Ok( () )
            } )?;
            tx.update::<File>( FILES , &abandoned.id , |file| {
                file.updated_at = Some( Time::now().plus_seconds( -25 * 3600 ) );
                Ok( () )
            } )?;
            tx.delete( USERS , bob.id )?;
            Ok( () )
        } )
        .unwrap();
    fs::write( dirs.finished().join( "stray-old" ) , b"x" ).unwrap();
    fs::write( dirs.finished().join( "stray-young" ) , b"x" ).unwrap();
    age_file( &dirs.finished().join( "stray-old" ) , 25 * 3600 );
    let note = sweep( &world.store , dirs , &settings() ).unwrap();
    assert_eq!( note , "removed 3 files, 1 strays" );
    let present = |id: &str| dirs.finished().join( id ).exists() || dirs.uploads().join( id ).exists();
    assert!( present( &kept.id ) && present( &deleted_just_now.id ) && present( &fresh.id ) );
    assert!( !present( &deleted_long_ago.id ) && !present( &orphan.id ) && !present( &abandoned.id ) );
    assert!(
        !dirs.finished().join( "stray-old" ).exists() && dirs.finished().join( "stray-young" ).exists()
    );
}

#[test]
fn downloads_name_the_file_in_both_header_forms() {
    assert_eq!(
        content_disposition( "Zoë report (1).pdf" ),
        "attachment; filename=\"Zo__report__1_.pdf\"; filename*=UTF-8''Zo%C3%AB%20report%20%281%29.pdf"
    );
    assert_eq!( content_disposition( "a~b" ) , "attachment; filename=\"a_b\"; filename*=UTF-8''a~b" );
}

#[test]
fn the_file_key_is_sealed_and_a_wrong_secret_does_not_open_it() {
    let world = World::new();
    let alice = world.user( "Alice" , Role::User );
    let file = world.upload( &alice , "a" , b"x" );
    assert!( !file.key.is_empty() );
    assert!( open_file_key( &world.store.key( "files" ) , &file.key ).is_ok() );
    assert!( open_file_key( &Key::random() , &file.key ).is_err() );
}

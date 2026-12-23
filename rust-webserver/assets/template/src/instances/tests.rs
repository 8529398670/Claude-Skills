//! What the owner does to instances, on an app with real folders.

use std::sync::Arc;

use tempfile::TempDir;

use super::operations::{ self , PortalCaller };
use super::*;
use crate::app::{ App , Parts };
use crate::assets::Assets;
use crate::backup::tests::{ key , layout_in , open_registry };
use crate::config::{ Live , Location , decode , defaults_text };
use crate::errors::as_refusal;
use crate::language::Language;
use crate::models::{ By , Kind , Role , users };

fn app() -> ( TempDir , Arc<App> ) {
    app_with( false )
}

fn app_with( two_factor_required: bool ) -> ( TempDir , Arc<App> ) {
    let dir = tempfile::tempdir().unwrap();
    let layout = layout_in( dir.path() );
    let root = key( "ab" );
    std::fs::write( &layout.secret_file , format!( "{}\n" , root.to_hex() ) ).unwrap();
    let registry = open_registry( &layout , &root );
    // The control database has its owner, as a first run makes it.
    registry.control().store.write( |tx| crate::models::owner::ensure_seat( tx ).map( |_| () ) ).unwrap();
    // Logging reaches for the runtime, as a request does.
    let runtime: &'static tokio::runtime::Runtime =
        Box::leak( Box::new( tokio::runtime::Runtime::new().unwrap() ) );
    std::mem::forget( runtime.enter() );
    let text = defaults_text().replace(
        "owner_two_factor_required: true",
        &format!( "owner_two_factor_required: {two_factor_required}" ),
    );
    assert!( text.contains( &format!( "owner_two_factor_required: {two_factor_required}" ) ) );
    let live =
        Live::new( &Location::of( layout.config_file.clone() ) , text.clone() , decode( &text ).unwrap() );
    let app = App::new( Parts {
        live,
        layout,
        key: root,
        instances: registry,
        assets: Assets::new( None ),
        language: Language::embedded().unwrap(),
        reload: None,
    } );
    ( dir , Arc::new( app ) )
}

fn refusal_status( err: &crate::errors::Error ) -> u16 {
    as_refusal( err ).unwrap().status
}

/// AUTH-20: a fresh server gets one instance to use, and only one.
#[test]
fn a_fresh_server_gets_the_default_instance_once() {
    let ( _dir , app ) = app();
    operations::ensure_one( &app.instances ).unwrap();
    operations::ensure_one( &app.instances ).unwrap();
    let rows = app.instances.list();
    assert_eq!( rows.iter().map( |row| row.name.as_str() ).collect::<Vec<_>>() , [ "Default" ] );
    let scope = app.instances.enter( &rows[ 0 ].iid ).unwrap().unwrap();
    let people = scope.store.read( |tx| users::list( tx ) ).unwrap();
    assert_eq!( people.iter().map( |user| user.kind ).collect::<Vec<_>>() , [ Kind::Owner ] );
}

#[test]
fn an_instance_is_made_with_its_seat_and_a_first_admin() {
    let ( _dir , app ) = app();
    let a = operations::create( &app , "Alpha" , None , None ).unwrap();
    let b = operations::create( &app , "Beta" , Some( "Bea" ) , None ).unwrap();
    assert_ne!( a.instance.iid , b.instance.iid );
    assert!( !a.login.credential.is_empty() );
    for ( made , admin_name ) in [ ( &a , "Instance admin" ) , ( &b , "Bea" ) ] {
        let scope = app.instances.enter( &made.instance.iid ).unwrap().unwrap();
        let rows = scope.store.read( |tx| users::list( tx ) ).unwrap();
        assert_eq!( rows.len() , 2 );
        assert!( rows.iter().any( |user| user.kind == Kind::Owner ) );
        let admin = rows.iter().find( |user| user.id == made.admin_user_id ).unwrap();
        assert_eq!( admin.role , Role::InstanceAdmin );
        assert_eq!( admin.display_name , admin_name );
        assert_eq!( scope.store.read( |tx| operations::accounts_in( tx ) ).unwrap().len() , 1 );
    }
    // One instance's link is nothing in the other.
    let id = a.login.link.id.clone();
    let other = app.instances.enter( &b.instance.iid ).unwrap().unwrap();
    let found = other
        .store
        .read( |tx| {
            tx.get::<crate::models::login_tokens::LoginToken>( crate::db::LOGIN_TOKENS , id.as_str() )
        } )
        .unwrap();
    assert!( found.is_none() );
    assert!( operations::create( &app , "  " , None , None ).is_err() );
    assert!( operations::create( &app , &"x".repeat( 81 ) , None , None ).is_err() );
}

#[test]
fn a_control_key_gets_a_twin_in_the_new_instance() {
    let ( _dir , app ) = app();
    let caller = PortalCaller { name: "Portal".into() , expires_at: None };
    let made = operations::create( &app , "Alpha" , None , Some( &caller ) ).unwrap();
    let ( key , name ) = made.portal_key.unwrap();
    assert_eq!( name , "Portal" );
    assert!( key.key.may_mint_keys );
    assert!( key.key.expires_at.is_some_and( |at| !at.is_past() ) );
    let scope = app.instances.enter( &made.instance.iid ).unwrap().unwrap();
    let twin = scope
        .store
        .read( |tx| users::list( tx ) )
        .unwrap()
        .into_iter()
        .find( |user| user.is_service() )
        .unwrap();
    assert!( twin.made_by_control );
}

#[test]
fn rename_limits_and_overrides_are_kept() {
    let ( _dir , app ) = app();
    let iid = operations::create( &app , "Alpha" , None , None ).unwrap().instance.iid;
    operations::rename( &app , &iid , " Renamed " ).unwrap();
    operations::set_limits(
        &app,
        &iid,
        Limits { max_accounts: 3 , storage_bytes: 100 , requests_per_minute: 7 },
    )
    .unwrap();
    operations::set_overrides(
        &app,
        &iid,
        Overrides { passwords_off: true , ..Overrides::default() },
    )
    .unwrap();
    let row = app.instances.get( &iid ).unwrap();
    assert_eq!( row.name , "Renamed" );
    assert_eq!( row.limits.max_accounts , 3 );
    assert!( row.auth_overrides.passwords_off && !row.auth_overrides.api_keys_off );
    assert!( operations::rename( &app , &iid , "" ).is_err() );
    let missing = operations::rename( &app , "abcdefghijkl" , "x" ).unwrap_err();
    assert_eq!( refusal_status( &missing ) , 404 );
}

#[test]
fn archiving_shuts_an_instance_and_restoring_opens_it() {
    let ( _dir , app ) = app();
    let iid = operations::create( &app , "Alpha" , None , None ).unwrap().instance.iid;
    operations::archive( &app , &iid ).unwrap();
    assert!( app.instances.enter( &iid ).unwrap().is_none() );
    assert_eq!( app.instances.get( &iid ).unwrap().status , Status::Archived );
    assert_eq!( refusal_status( &operations::open_active( &app.instances , &iid ).err().unwrap() ) , 409 );
    operations::unarchive( &app , &iid ).unwrap();
    assert!( app.instances.enter( &iid ).unwrap().is_some() );
    assert_eq!( refusal_status( &operations::unarchive( &app , &iid ).unwrap_err() ) , 409 );
}

#[test]
fn only_what_was_archived_long_enough_is_purged() {
    let ( _dir , app ) = app();
    let old = operations::create( &app , "Old" , None , None ).unwrap().instance.iid;
    let recent = operations::create( &app , "Recent" , None , None ).unwrap().instance.iid;
    let active = operations::create( &app , "Active" , None , None ).unwrap().instance.iid;
    for iid in [ &old , &recent ] {
        operations::archive( &app , iid ).unwrap();
    }
    let days = app.config().instances.purge_after_days;
    app.instances
        .update( &old , |row| {
            row.archived_at = Some( crate::time::Time::now().plus_days( -days - 1 ) );
            Ok( () )
        } )
        .unwrap();
    assert_eq!( operations::purge_archived( &app ).unwrap() , "purged 1" );
    assert_eq!( app.instances.get( &old ).unwrap().status , Status::Purged );
    assert!( !app.instances.folder( &old ).exists() );
    assert!( app.instances.folder( &recent ).exists() );
    assert!( app.instances.folder( &active ).exists() );
    assert_eq!( operations::purge_archived( &app ).unwrap() , "purged 0" );
    assert_eq!( refusal_status( &operations::open_active( &app.instances , &old ).err().unwrap() ) , 410 );
    assert_eq!( refusal_status( &operations::unarchive( &app , &old ).unwrap_err() ) , 410 );
}

fn request( iid: &str , to_iid: &str , user_id: u64 ) -> MoveRequest {
    MoveRequest {
        iid: iid.into(),
        user_id,
        to_iid: to_iid.into(),
        into_user_id: None,
        keep_source: false,
        dry_run: false,
        on_name_clash: None,
    }
}

fn person( app: &App , iid: &str , name: &str ) -> u64 {
    let scope = app.instances.enter( iid ).unwrap().unwrap();
    scope
        .store
        .write( |tx| {
            let made = users::create(
                tx,
                &By::Operator,
                users::NewUser { display_name: name.into() , role: Role::User , expires_at: None },
            )?;
            // >>> feature:shortcuts
            crate::models::shortcuts::set(
                tx,
                made.id,
                [ ( "go".to_string() , "g".to_string() ) ].into(),
            )?;
            // <<< feature:shortcuts
            Ok( made.id )
        } )
        .unwrap()
}

fn names( app: &App , iid: &str ) -> Vec<String> {
    let scope = app.instances.enter( iid ).unwrap().unwrap();
    let mut found: Vec<String> = scope
        .store
        .read( |tx| operations::accounts_in( tx ) )
        .unwrap()
        .into_iter()
        .map( |user| user.display_name )
        .collect();
    found.sort();
    found
}

#[test]
fn an_account_moves_with_its_data_and_leaves_the_source() {
    let ( _dir , app ) = app();
    let a = operations::create( &app , "A" , Some( "Admin A" ) , None ).unwrap().instance.iid;
    let b = operations::create( &app , "B" , Some( "Admin B" ) , None ).unwrap().instance.iid;
    let id = person( &app , &a , "Mover" );

    let dry = MoveRequest { dry_run: true , ..request( &a , &b , id ) };
    let tried = move_account( &app , &dry ).unwrap();
    assert!( tried.dry_run && !tried.source_deleted && tried.user_id == 0 && tried.created );
    assert_eq!( names( &app , &a ) , [ "Admin A" , "Mover" ] );
    assert_eq!( names( &app , &b ) , [ "Admin B" ] );

    let done = move_account( &app , &request( &a , &b , id ) ).unwrap();
    assert!( done.created && done.source_deleted && done.user_id > 0 );
    assert_eq!( names( &app , &a ) , [ "Admin A" ] );
    assert_eq!( names( &app , &b ) , [ "Admin B" , "Mover" ] );
    // >>> feature:shortcuts
    let scope = app.instances.enter( &b ).unwrap().unwrap();
    let moved = scope.store.read( |tx| users::require( tx , done.user_id ) ).unwrap();
    assert_eq!( moved.shortcuts.get( "go" ).map( String::as_str ) , Some( "g" ) );
    // <<< feature:shortcuts
}

#[test]
fn keeping_the_source_leaves_it_in_both() {
    let ( _dir , app ) = app();
    let a = operations::create( &app , "A" , Some( "Admin A" ) , None ).unwrap().instance.iid;
    let b = operations::create( &app , "B" , Some( "Admin B" ) , None ).unwrap().instance.iid;
    let id = person( &app , &a , "Mover" );
    let done =
        move_account( &app , &MoveRequest { keep_source: true , ..request( &a , &b , id ) } ).unwrap();
    assert!( !done.source_deleted );
    assert_eq!( names( &app , &a ) , [ "Admin A" , "Mover" ] );
    assert_eq!( names( &app , &b ) , [ "Admin B" , "Mover" ] );
    // Again, into the account made: merged, not made twice.
    let again = move_account(
        &app,
        &MoveRequest { keep_source: true , into_user_id: Some( done.user_id ) , ..request( &a , &b , id ) },
    )
    .unwrap();
    assert!( !again.created );
    assert_eq!( names( &app , &b ) , [ "Admin B" , "Mover" ] );
}

#[test]
fn a_move_is_refused_in_the_order_the_spec_gives() {
    let ( _dir , app ) = app();
    let a = operations::create( &app , "A" , Some( "Admin A" ) , None ).unwrap().instance.iid;
    let b = operations::create( &app , "B" , Some( "Admin B" ) , None ).unwrap().instance.iid;
    let id = person( &app , &a , "Mover" );
    let status = |request: MoveRequest| refusal_status( &move_account( &app , &request ).unwrap_err() );
    assert_eq!( status( request( "abcdefghijkl" , &b , id ) ) , 404 );
    assert_eq!( status( request( &a , "abcdefghijkl" , id ) ) , 404 );
    assert_eq!( status( request( &a , &a , id ) ) , 400 );
    assert_eq!( status( request( &a , &b , 9999 ) ) , 404 );
    // The seat, and a service account, never move.
    let seat = app
        .instances
        .enter( &a )
        .unwrap()
        .unwrap()
        .store
        .read( |tx| crate::models::owner::owner_id( tx ) )
        .unwrap()
        .unwrap();
    let code = |request: MoveRequest| {
        as_refusal( &move_account( &app , &request ).unwrap_err() ).unwrap().sent_code()
    };
    assert_eq!( code( request( &a , &b , seat ) ) , Some( crate::errors::code::OWNER_SEAT ) );
    let source = app.instances.enter( &a ).unwrap().unwrap();
    let service = source
        .store
        .write( |tx| users::create_service( tx , &By::Operator , "Portal" , false ) )
        .unwrap()
        .id;
    assert_eq!( code( request( &a , &b , service ) ) , Some( crate::errors::code::CONFLICT ) );
    source.store.write( |tx| tx.delete( crate::db::USERS , service ) ).unwrap();
    // An account that is not there comes before a request that makes no sense.
    assert_eq!( status( request( &a , &a , 9999 ) ) , 404 );
    let into_nobody = MoveRequest { into_user_id: Some( 9999 ) , ..request( &a , &b , id ) };
    assert_eq!( status( into_nobody ) , 404 );
    let odd = MoveRequest { on_name_clash: Some( "replace".into() ) , ..request( &a , &b , id ) };
    assert_eq!( status( odd ) , 400 );
    // A full target.
    operations::set_limits( &app , &b , Limits { max_accounts: 1 , ..Limits::default() } ).unwrap();
    let full =
        as_refusal( &move_account( &app , &request( &a , &b , id ) ).unwrap_err() ).unwrap().sent_code();
    assert_eq!( full , Some( crate::errors::code::INSTANCE_FULL ) );
    assert_eq!( names( &app , &a ) , [ "Admin A" , "Mover" ] );
    assert_eq!( names( &app , &b ) , [ "Admin B" ] );
    // An archived target.
    operations::set_limits( &app , &b , Limits::default() ).unwrap();
    operations::archive( &app , &b ).unwrap();
    assert_eq!( status( request( &a , &b , id ) ) , 409 );
    assert_eq!( names( &app , &a ) , [ "Admin A" , "Mover" ] );
}

#[test]
fn a_second_instance_needs_the_owner_to_have_two_factor() {
    let ( _dir , app ) = app_with( true );
    // The first is free; the second is refused until the owner has it on.
    operations::create( &app , "A" , None , None ).unwrap();
    let refused = operations::create( &app , "B" , None , None ).err().unwrap();
    assert_eq!(
        as_refusal( &refused ).unwrap().sent_code(),
        Some( crate::errors::code::TWO_FACTOR_NEEDED )
    );
    assert_eq!( app.instances.list().len() , 1 );
}

#[test]
fn the_cookie_carries_only_the_sealed_credential() {
    let ( _dir , app ) = app();
    let set = crate::security::session_cookie( &app , "id.secret" );
    let pair = set.split( ';' ).next().unwrap();
    assert!( !pair.split_once( '=' ).unwrap().1.contains( "secret" ) );
    let mut headers = axum::http::HeaderMap::new();
    headers.insert( axum::http::header::COOKIE , pair.parse().unwrap() );
    let found = crate::security::cookie_credential( &app , &headers );
    assert_eq!( found.as_deref() , Some( "id.secret" ) );
}

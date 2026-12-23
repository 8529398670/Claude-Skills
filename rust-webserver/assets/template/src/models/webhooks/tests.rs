// whole-file feature:webhooks
use std::sync::{ Arc , Mutex , MutexGuard };

use serde_json::Value;
use tokio::io::{ AsyncReadExt , AsyncWriteExt };
use tokio::net::TcpListener;

use super::*;
use crate::models::Role;
use crate::models::test_world::World;

/// `emit` reads a process-wide switch, so the tests that flip it or count what
/// it queued take turns.
static TURN: Mutex<()> = Mutex::new( () );

fn turn() -> MutexGuard<'static , ()> {
    TURN.lock().unwrap_or_else( |p| p.into_inner() )
}

fn cases() -> Value {
    serde_json::from_str( include_str!( "../testdata/webhook_cases.json" ) ).expect( "the cases parse" )
}

fn private() -> Settings {
    Settings { allow_private_targets: true , ..Settings::default() }
}

fn names( list: &[ &str ] ) -> Vec<String> {
    list.iter().map( |name| name.to_string() ).collect()
}

fn made( world: &World , name: &str , url: &str , events: &[ &str ] ) -> NewWebhook {
    let by = By::Account { id: 1 , key: String::new() };
    world
        .store
        .write( |tx| {
            owner::set_owner( tx , 1 )?;
            create( tx , &private() , &by , name , url , &names( events ) )
        } )
        .unwrap()
}

#[test]
fn only_the_owner_changes_webhooks() {
    let world = World::new();
    let hook = made( &world , "one" , "https://a.example.com/in" , &[ "*" ] ).webhook;
    let other = By::Account { id: 2 , key: String::new() };
    let refused = [
        world.store.write( |tx| set_enabled_for( tx , &other , &hook.id , false ).map( |_| () ) ),
        world.store.write( |tx| rename( tx , &other , &hook.id , "two" , None ).map( |_| () ) ),
        world.store.write( |tx| rotate_secret( tx , &other , &hook.id ).map( |_| () ) ),
        world.store.write( |tx| send_test( tx , &other , &hook.id ) ),
        world.store.write( |tx| delete( tx , &other , &hook.id ) ),
    ];
    for result in refused {
        assert_eq!( refusal_of( result ).0 , 403 );
    }
}

fn deliveries_of( world: &World ) -> Vec<Delivery> {
    world.store.read( |tx| tx.list::<Delivery>( WEBHOOK_DELIVERIES ) ).unwrap()
}

fn emit_now( world: &World , by: &By , name: &str , data: Value ) {
    world
        .store
        .write( |tx| {
            emit( tx , by , name , data );
            Ok( () )
        } )
        .unwrap();
}

fn refusal_of<T: std::fmt::Debug>( result: Result<T> ) -> ( u16 , String ) {
    let err = result.unwrap_err();
    let refusal = crate::errors::as_refusal( &err ).unwrap();
    ( refusal.status , refusal.message.clone() )
}

#[test]
fn signatures_match_the_shared_vectors() {
    let cases = cases();
    for case in cases[ "signatures" ].as_array().unwrap() {
        let header = sign(
            case[ "secret" ].as_str().unwrap(),
            case[ "timestamp" ].as_i64().unwrap(),
            case[ "body" ].as_str().unwrap(),
        );
        assert_eq!( header , case[ "header" ].as_str().unwrap() );
    }
}

#[test]
fn blocked_and_allowed_addresses_match_the_shared_lists() {
    let cases = cases();
    for text in cases[ "blocked" ].as_array().unwrap() {
        let address: IpAddr = text.as_str().unwrap().parse().unwrap();
        assert!( blocked( address ) , "{text} should be blocked" );
    }
    for text in cases[ "allowed" ].as_array().unwrap() {
        let address: IpAddr = text.as_str().unwrap().parse().unwrap();
        assert!( !blocked( address ) , "{text} should be allowed" );
    }
}

#[test]
fn urls_match_the_shared_cases() {
    let cases = cases();
    for case in cases[ "urls" ].as_array().unwrap() {
        let url = case[ "url" ].as_str().unwrap();
        let allowed = check_url( url , case[ "allow_private" ].as_bool().unwrap() ).is_ok();
        assert_eq!( allowed , case[ "ok" ].as_bool().unwrap() , "{url}" );
    }
}

#[test]
fn an_event_is_queued_for_each_endpoint_that_wants_it() {
    let _turn = turn();
    let world = World::new();
    let all = made( &world , "all" , "https://a.example.com/in" , &[ "*" ] );
    let some = made( &world , "some" , "https://b.example.com/in" , &[ "file.uploaded" ] );
    let other = made( &world , "other" , "https://c.example.com/in" , &[ "user.created" ] );
    let off = made( &world , "off" , "https://d.example.com/in" , &[ "*" ] );
    let gone = made( &world , "gone" , "https://e.example.com/in" , &[ "*" ] );
    let by = By::Operator;
    world.store.write( |tx| set_enabled_for( tx , &by , &off.webhook.id , false ) ).unwrap();
    world.store.write( |tx| delete( tx , &by , &gone.webhook.id ) ).unwrap();
    emit_now( &world , &by , event::FILE_UPLOADED , json!( { "file_id": "f1" } ) );
    let mut queued: Vec<String> =
        deliveries_of( &world ).into_iter().map( |row| row.webhook_id ).collect();
    queued.sort();
    let mut wanted = vec![ all.webhook.id , some.webhook.id ];
    wanted.sort();
    assert_eq!( queued , wanted );
    assert!( !other.webhook.id.is_empty() );
}

#[test]
fn the_test_event_is_never_reached_by_a_star() {
    let hook = Webhook { enabled: true , events: names( &[ "*" ] ) , ..Webhook::default() };
    assert!( hook.wants( "job.failed" ) );
    assert!( !hook.wants( event::WEBHOOK_TEST ) );
}

#[test]
fn nothing_is_queued_while_the_feature_is_off() {
    let _turn = turn();
    let world = World::new();
    made( &world , "all" , "https://a.example.com/in" , &[ "*" ] );
    set_enabled( false );
    emit_now( &world , &By::Operator , event::JOB_FAILED , json!( { "job": "x" } ) );
    set_enabled( true );
    assert!( deliveries_of( &world ).is_empty() );
}

#[test]
fn the_body_is_rendered_once_with_the_delivery_id_and_the_actor() {
    let _turn = turn();
    let world = World::new();
    let admin = world.user( "Ada" , Role::Admin );
    made( &world , "all" , "https://a.example.com/in" , &[ "*" ] );
    emit_now( &world , &world.by( &admin ) , event::USER_DELETED , json!( { "user_id": 4 } ) );
    let row = deliveries_of( &world ).remove( 0 );
    let body: Value = serde_json::from_str( &row.body ).unwrap();
    assert_eq!( body[ "id" ] , row.id.as_str() );
    assert_eq!( body[ "event" ] , "user.deleted" );
    assert_eq!( body[ "data" ] , json!( { "user_id": 4 } ) );
    assert_eq!( body[ "actor" ] , json!( { "actor_user_id": admin.id , "actor_name": "Ada" } ) );
    assert!( body[ "created_at" ].is_string() );
    assert_eq!( ( row.status , row.attempts ) , ( Status::Pending , 0 ) );
}

#[test]
fn an_event_nobody_caused_has_no_actor() {
    let _turn = turn();
    let world = World::new();
    made( &world , "all" , "https://a.example.com/in" , &[ "*" ] );
    emit_now( &world , &By::Operator , event::JOB_FAILED , json!( { "job": "x" } ) );
    let body: Value = serde_json::from_str( &deliveries_of( &world )[ 0 ].body ).unwrap();
    assert!( body.get( "actor" ).is_none() );
}

#[test]
fn an_event_rolled_back_with_its_change_leaves_nothing() {
    let _turn = turn();
    let world = World::new();
    made( &world , "all" , "https://a.example.com/in" , &[ "*" ] );
    let failed: Result<()> = world.store.write( |tx| {
        emit( tx , &By::Operator , event::JOB_FAILED , json!( { "job": "x" } ) );
        anyhow::bail!( "the change failed" )
    } );
    assert!( failed.is_err() );
    assert!( deliveries_of( &world ).is_empty() );
}

#[test]
fn create_shows_the_secret_once_and_keeps_it_sealed() {
    let world = World::new();
    let new = made( &world , " hook " , "https://a.example.com/in" , &[ "user.created" , "user.created" ] );
    assert!( new.secret.starts_with( "whsec_" ) );
    assert_eq!( new.secret.len() , "whsec_".len() + 32 );
    let stored = world.store.read( |tx| get( tx , &new.webhook.id ) ).unwrap();
    assert_eq!( ( stored.name.as_str() , stored.events.len() ) , ( "hook" , 1 ) );
    assert_ne!( stored.secret , new.secret );
    assert_eq!( world.store.key( "webhooks" ).open_text( &stored.secret ).unwrap() , new.secret );
    assert!( serde_json::to_value( &new.webhook ).unwrap().get( "secret" ).is_none() );
}

#[test]
fn create_checks_name_url_events_and_the_target() {
    let world = World::new();
    let by = By::Operator;
    let try_create = |name: &str , url: &str , events: &[ &str ]| {
        world
            .store
            .write( |tx| create( tx , &Settings::default() , &by , name , url , &names( events ) ) )
            .map( |_| () )
    };
    let message =
        "name must be 1-80 characters, the url at most 2000, and at least one known event picked";
    assert_eq!( refusal_of( try_create( " " , "https://a.example.com" , &[ "*" ] ) ) , ( 400 , message.into() ) );
    assert_eq!( refusal_of( try_create( "x" , "https://a.example.com" , &[] ) ).0 , 400 );
    assert_eq!( refusal_of( try_create( "x" , "https://a.example.com" , &[ "webhook.test" ] ) ).0 , 400 );
    assert_eq!( refusal_of( try_create( "x" , "http://a.example.com" , &[ "*" ] ) ).0 , 400 );
    assert_eq!(
        refusal_of( try_create( "x" , "https://127.0.0.1/in" , &[ "*" ] ) ).1,
        "that address is private, and webhooks.allow_private_targets is off"
    );
    try_create( "x" , "https://a.example.com" , &[ "*" ] ).unwrap();
}

#[test]
fn rename_and_target_changes_take_expect() {
    let world = World::new();
    let hook = made( &world , "one" , "https://a.example.com/in" , &[ "*" ] ).webhook;
    let by = By::Operator;
    world.store.write( |tx| rename( tx , &by , &hook.id , "two" , Some( "one" ) ) ).unwrap();
    let stale = world.store.write( |tx| rename( tx , &by , &hook.id , "three" , Some( "one" ) ) );
    assert_eq!( refusal_of( stale ).0 , 409 );
    assert_eq!(
        refusal_of( world.store.write( |tx| rename( tx , &by , &hook.id , "" , None ) ) ).1,
        "name must be 1-80 characters"
    );
    let stale = world.store.write( |tx| {
        set_target(
            tx,
            &Settings::default(),
            &by,
            &hook.id,
            "https://b.example.com",
            &names( &[ "*" ] ),
            Some( "https://old" ),
        )
    } );
    assert_eq!(
        refusal_of( stale ),
        ( 409 , "the webhook was changed somewhere else in the meantime".into() )
    );
    let changed = world
        .store
        .write( |tx| {
            set_target(
                tx,
                &Settings::default(),
                &by,
                &hook.id,
                "https://b.example.com",
                &names( &[ "job.failed" ] ),
                Some( &hook.url ),
            )
        } )
        .unwrap();
    assert_eq!(
        ( changed.url.as_str() , changed.events.as_slice() ),
        ( "https://b.example.com" , [ "job.failed".to_string() ].as_slice() )
    );
}

#[test]
fn rotating_the_secret_replaces_it_at_once() {
    let world = World::new();
    let new = made( &world , "one" , "https://a.example.com/in" , &[ "*" ] );
    let rotated =
        world.store.write( |tx| rotate_secret( tx , &By::Operator , &new.webhook.id ) ).unwrap();
    assert_ne!( rotated.secret , new.secret );
    let stored = world.store.read( |tx| get( tx , &new.webhook.id ) ).unwrap();
    assert_eq!( world.store.key( "webhooks" ).open_text( &stored.secret ).unwrap() , rotated.secret );
}

#[test]
fn delete_and_restore_follow_the_window() {
    let world = World::new();
    let hook = made( &world , "one" , "https://a.example.com/in" , &[ "*" ] ).webhook;
    let by = By::Account { id: 1 , key: String::new() };
    world.store.write( |tx| delete( tx , &by , &hook.id ) ).unwrap();
    assert_eq!( refusal_of( world.store.read( |tx| get( tx , &hook.id ) ) ).0 , 404 );
    assert!( world.store.write( |tx| restore( tx , &by , &hook.id ) ).is_ok() );
    world.store.write( |tx| delete( tx , &by , &hook.id ) ).unwrap();
    world
        .store
        .write( |tx| {
            tx.update::<Webhook>( WEBHOOKS , &hook.id , |row| {
                row.deleted_at = Some( Time::now().plus_seconds( -700 ) );
                Ok( () )
            } )
        } )
        .unwrap();
    assert_eq!( refusal_of( world.store.write( |tx| restore( tx , &by , &hook.id ) ) ).0 , 409 );
    assert_eq!( world.store.write( purge ).unwrap() , 1 );
}

#[test]
fn a_test_send_reaches_a_switched_off_endpoint_and_fails_there() {
    let world = World::new();
    let hook = made( &world , "one" , "https://a.example.com/in" , &[ "user.created" ] ).webhook;
    let by = By::Operator;
    world.store.write( |tx| set_enabled_for( tx , &by , &hook.id , false ) ).unwrap();
    world.store.write( |tx| send_test( tx , &by , &hook.id ) ).unwrap();
    let rows = deliveries_of( &world );
    assert_eq!( rows[ 0 ].event , "webhook.test" );
    let body: Value = serde_json::from_str( &rows[ 0 ].body ).unwrap();
    assert_eq!( body[ "data" ] , json!( { "webhook_id": hook.id } ) );
}

#[test]
fn resend_copies_a_failed_delivery_under_a_new_id_with_the_same_body() {
    let world = World::new();
    let hook = made( &world , "one" , "https://a.example.com/in" , &[ "*" ] ).webhook;
    let by = By::Operator;
    world.store.write( |tx| send_test( tx , &by , &hook.id ) ).unwrap();
    let original = deliveries_of( &world ).remove( 0 );
    let pending = world.store.write( |tx| resend( tx , &by , &hook.id , &original.id ) );
    assert_eq!( refusal_of( pending ) , ( 409 , "delivery_not_failed".into() ) );
    let missing = world.store.write( |tx| resend( tx , &by , &hook.id , "nope" ) );
    assert_eq!( refusal_of( missing ) , ( 404 , "no such delivery".into() ) );
    world
        .store
        .write( |tx| {
            tx.update::<Delivery>( WEBHOOK_DELIVERIES , &original.id , |row| {
                row.status = Status::Failed;
                Ok( () )
            } )
        } )
        .unwrap();
    world.store.write( |tx| resend( tx , &by , &hook.id , &original.id ) ).unwrap();
    let rows = deliveries_of( &world );
    assert_eq!( rows.len() , 2 );
    let again = rows.iter().find( |row| row.id != original.id ).unwrap();
    assert_eq!( ( again.body.as_str() , again.status ) , ( original.body.as_str() , Status::Pending ) );
}

#[test]
fn deliveries_list_newest_first_without_bodies() {
    let world = World::new();
    let hook = made( &world , "one" , "https://a.example.com/in" , &[ "*" ] ).webhook;
    for _ in 0..3 {
        world.store.write( |tx| send_test( tx , &By::Operator , &hook.id ) ).unwrap();
    }
    let page = world.store.read( |tx| deliveries( tx , &hook.id , 2 , 0 ) ).unwrap();
    assert_eq!( ( page.rows.len() , page.next , page.total ) , ( 2 , Some( 2 ) , 3 ) );
    assert!( serde_json::to_value( &page.rows[ 0 ] ).unwrap().get( "body" ).is_none() );
    assert!( page.rows[ 0 ].created_at >= page.rows[ 1 ].created_at );
}

// ---------------------------------------------------------------------------
// Sending, against a listener on this machine

#[derive( Debug , Clone )]
struct Seen {
    headers: Vec<( String , String )>,
    body: String,
}

/// Answers every request with `status` and writes down what it was sent.
async fn receiver( status: u16 ) -> ( String , Arc<Mutex<Vec<Seen>>> ) {
    let listener = TcpListener::bind( "127.0.0.1:0" ).await.unwrap();
    let url = format!( "http://{}/in" , listener.local_addr().unwrap() );
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let log = seen.clone();
    tokio::spawn( async move {
        loop {
            let Ok( ( mut socket , _ ) ) = listener.accept().await else { return };
            let log = log.clone();
            tokio::spawn( async move {
                let mut raw = Vec::new();
                let mut chunk = [ 0u8; 4096 ];
                let ( head_end , length ) = loop {
                    let count = socket.read( &mut chunk ).await.unwrap_or( 0 );
                    if count == 0 {
                        return;
                    }
                    raw.extend_from_slice( &chunk[ ..count ] );
                    if let Some( at ) = raw.windows( 4 ).position( |w| w == b"\r\n\r\n" ) {
                        let head = String::from_utf8_lossy( &raw[ ..at ] ).to_lowercase();
                        let length = head
                            .lines()
                            .find_map( |line| line.strip_prefix( "content-length:" ) )
                            .and_then( |value| value.trim().parse::<usize>().ok() )
                            .unwrap_or( 0 );
                        break ( at + 4 , length );
                    }
                };
                while raw.len() < head_end + length {
                    let count = socket.read( &mut chunk ).await.unwrap_or( 0 );
                    if count == 0 {
                        break;
                    }
                    raw.extend_from_slice( &chunk[ ..count ] );
                }
                let head = String::from_utf8_lossy( &raw[ ..head_end ] ).to_string();
                let headers = head
                    .lines()
                    .skip( 1 )
                    .filter_map( |line| line.split_once( ':' ) )
                    .map( |( name , value )| ( name.trim().to_lowercase() , value.trim().to_string() ) )
                    .collect();
                let body = String::from_utf8_lossy( &raw[ head_end.. ] ).to_string();
                log.lock().unwrap().push( Seen { headers , body } );
                let extra = if ( 300..400 ).contains( &status ) {
                    "Location: http://127.0.0.1:1/elsewhere\r\n"
                } else {
                    ""
                };
                let reply = format!(
                    "HTTP/1.1 {status} X\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = socket.write_all( reply.as_bytes() ).await;
                let _ = socket.shutdown().await;
            } );
        }
    } );
    ( url , seen )
}

fn header<'a>( seen: &'a Seen , name: &str ) -> &'a str {
    seen.headers.iter().find( |( key , _ )| key == name ).map_or( "" , |( _ , value )| value.as_str() )
}

async fn queue_one( world: &World , url: &str ) -> ( NewWebhook , Delivery ) {
    let _turn = turn();
    let new = made( world , "one" , url , &[ "*" ] );
    emit_now( world , &By::Operator , event::JOB_FAILED , json!( { "job": "x" } ) );
    let row = deliveries_of( world ).remove( 0 );
    ( new , row )
}

#[tokio::test]
async fn a_delivery_is_posted_signed_and_marked_delivered() {
    let world = World::new();
    let ( url , seen ) = receiver( 200 ).await;
    let ( new , row ) = queue_one( &world , &url ).await;
    let outcome = send_due( &world.store , &private() ).await.unwrap();
    assert_eq!(
        ( outcome , outcome.note() ),
        ( Outcome { sent: 1 , failed: 0 } , "sent 1, failed 0".to_string() )
    );
    let seen = seen.lock().unwrap()[ 0 ].clone();
    assert_eq!( seen.body , row.body );
    assert_eq!( header( &seen , "content-type" ) , "application/json" );
    assert_eq!( header( &seen , "user-agent" ) , "webhooks" );
    assert_eq!( header( &seen , "x-webhook-event" ) , "job.failed" );
    assert_eq!( header( &seen , "x-webhook-delivery" ) , row.id );
    let signature = header( &seen , "x-webhook-signature" );
    let ( stamp , _ ) = signature.strip_prefix( "t=" ).unwrap().split_once( ',' ).unwrap();
    assert_eq!( signature , sign( &new.secret , stamp.parse().unwrap() , &row.body ) );
    let done = deliveries_of( &world ).remove( 0 );
    assert_eq!( ( done.status , done.attempts , done.last_status ) , ( Status::Delivered , 1 , Some( 200 ) ) );
    assert!( done.finished_at.is_some() );
    assert_eq!( send_due( &world.store , &private() ).await.unwrap().note() , "nothing to send" );
}

#[tokio::test]
async fn a_failed_attempt_waits_its_backoff_and_the_sixth_is_final() {
    let world = World::new();
    let ( url , _seen ) = receiver( 500 ).await;
    let ( _ , row ) = queue_one( &world , &url ).await;
    let waits = [ 60 , 300 , 1800 , 7200 , 43200 ];
    for ( attempt , wait ) in waits.iter().enumerate() {
        let outcome = send_due( &world.store , &private() ).await.unwrap();
        assert_eq!( outcome.failed , 1 , "attempt {}" , attempt + 1 );
        let now = world
            .store
            .read( |tx| tx.get::<Delivery>( WEBHOOK_DELIVERIES , row.id.as_str() ) )
            .unwrap()
            .unwrap();
        assert_eq!(
            ( now.status , now.attempts , now.last_error.as_str() ),
            ( Status::Pending , attempt as u32 + 1 , "status 500" )
        );
        let due_in = now.next_attempt_at.unwrap().seconds_since( Time::now() );
        assert!( ( wait - 3..=*wait ).contains( &due_in ) , "wait {due_in} for attempt {}" , attempt + 1 );
        // Make it due again.
        world
            .store
            .write( |tx| {
                tx.update::<Delivery>( WEBHOOK_DELIVERIES , &row.id , |d| {
                    d.next_attempt_at = Some( Time::now().plus_seconds( -1 ) );
                    Ok( () )
                } )
            } )
            .unwrap();
    }
    send_due( &world.store , &private() ).await.unwrap();
    let last = deliveries_of( &world ).remove( 0 );
    assert_eq!( ( last.status , last.attempts ) , ( Status::Failed , 6 ) );
}

#[tokio::test]
async fn a_redirect_is_a_failure_and_is_not_followed() {
    let world = World::new();
    let ( url , seen ) = receiver( 302 ).await;
    queue_one( &world , &url ).await;
    send_due( &world.store , &private() ).await.unwrap();
    assert_eq!( deliveries_of( &world )[ 0 ].last_error , "status 302" );
    assert_eq!( seen.lock().unwrap().len() , 1 );
}

#[tokio::test]
async fn an_endpoint_that_is_off_fails_for_good_at_once() {
    let world = World::new();
    let ( url , seen ) = receiver( 200 ).await;
    let ( new , _ ) = queue_one( &world , &url ).await;
    world.store.write( |tx| set_enabled_for( tx , &By::Operator , &new.webhook.id , false ) ).unwrap();
    send_due( &world.store , &private() ).await.unwrap();
    let row = deliveries_of( &world ).remove( 0 );
    assert_eq!( ( row.status , row.last_error.as_str() ) , ( Status::Failed , "the endpoint is off" ) );
    assert!( seen.lock().unwrap().is_empty() );
}

#[tokio::test]
async fn a_target_that_is_now_private_fails_for_good_without_a_request() {
    let world = World::new();
    let ( url , seen ) = receiver( 200 ).await;
    queue_one( &world , &url ).await;
    // The setting went off after the endpoint was made.
    send_due( &world.store , &Settings::default() ).await.unwrap();
    let row = deliveries_of( &world ).remove( 0 );
    assert_eq!( row.status , Status::Failed );
    assert!(
        row.last_error.starts_with( "the url must be a full https address" ),
        "{}",
        row.last_error
    );
    assert!( seen.lock().unwrap().is_empty() );
}

#[tokio::test]
async fn a_signing_secret_that_does_not_open_fails_for_good() {
    let world = World::new();
    let ( url , _seen ) = receiver( 200 ).await;
    let ( new , _ ) = queue_one( &world , &url ).await;
    world
        .store
        .write( |tx| {
            tx.update::<Webhook>( WEBHOOKS , &new.webhook.id , |row| {
                row.secret = "garbage".into();
                Ok( () )
            } )
        } )
        .unwrap();
    send_due( &world.store , &private() ).await.unwrap();
    let row = deliveries_of( &world ).remove( 0 );
    assert_eq!(
        ( row.status , row.last_error.as_str() ),
        ( Status::Failed , "the signing secret could not be read" )
    );
}

#[tokio::test]
async fn a_run_sends_at_most_fifty_oldest_first() {
    let world = World::new();
    let ( url , seen ) = receiver( 200 ).await;
    let ( new , _ ) = queue_one( &world , &url ).await;
    world
        .store
        .write( |tx| {
            for at in 0..59 {
                let mut row = new_delivery( &new.webhook.id , "job.failed" , &json!( { "n": at } ) , None );
                row.created_at = Some( Time::now().plus_seconds( at + 1 ) );
                row.next_attempt_at = Some( Time::now().plus_seconds( -1 ) );
                tx.put( WEBHOOK_DELIVERIES , &row.id , &row )?;
            }
            Ok( () )
        } )
        .unwrap();
    assert_eq!( send_due( &world.store , &private() ).await.unwrap().sent , 50 );
    assert_eq!( seen.lock().unwrap().len() , 50 );
    assert_eq!( send_due( &world.store , &private() ).await.unwrap().sent , 10 );
}

#[tokio::test]
async fn the_resolver_refuses_a_name_that_only_reaches_private_space() {
    use reqwest::dns::Resolve;
    let strict = PublicOnly { allow_private: false };
    let refused = strict.resolve( "localhost".parse().unwrap() ).await;
    assert!( refused.is_err() );
    let lax = PublicOnly { allow_private: true };
    assert!( lax.resolve( "localhost".parse().unwrap() ).await.is_ok() );
}

// whole-file feature:logs
use std::sync::Arc;
use std::sync::atomic::{ AtomicUsize , Ordering };

use super::store::QUEUE_LIMIT;
use super::*;
use crate::encryption::Key;
use crate::time::Time;

fn open( dir: &std::path::Path , encrypt: bool , max_file_bytes: u64 ) -> Logs {
    Logs::open(
        LogSettings { dir: dir.to_path_buf() , key: Key::random() , encrypt , max_file_bytes },
        || {},
    )
    .unwrap()
}

fn entry_on( date: &str , msg: &str ) -> Entry {
    let mut entry = Entry::system( msg );
    entry.ts = Time::parse( &format!( "{date}T12:00:00Z" ) ).unwrap();
    entry
}

fn all( logs: &Logs , date: &str ) -> Vec<String> {
    let page = logs.read_day( date , &Query::default() , &IpNames::default() , None , 1000 ).unwrap();
    page.entries.into_iter().map( |record| record.entry.msg ).collect()
}

fn names() -> IpNames {
    IpNames::default()
}

#[test]
fn entries_reach_the_disk_in_a_day_file() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    logs.log( entry_on( "2026-03-01" , "one" ) );
    logs.log( entry_on( "2026-03-01" , "two" ) );
    logs.flush();
    let text = std::fs::read_to_string( dir.path().join( "2026-03-01.jsonl" ) ).unwrap();
    assert_eq!( text.lines().count() , 2 );
    assert!( text.starts_with( '{' ) );
    logs.close();
}

#[test]
fn sealed_lines_are_not_json_and_still_read() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , true , 1 << 20 );
    logs.log( entry_on( "2026-03-01" , "secret words" ) );
    logs.flush();
    let text = std::fs::read_to_string( dir.path().join( "2026-03-01.jsonl" ) ).unwrap();
    assert!( !text.starts_with( '{' ) );
    assert!( !text.contains( "secret words" ) );
    assert_eq!( all( &logs , "2026-03-01" ) , [ "secret words" ] );
    logs.close();
}

#[test]
fn a_file_that_reaches_its_limit_continues_in_a_new_part() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 300 );
    for number in 0..10 {
        logs.log( entry_on( "2026-03-01" , &format!( "line {number}" ) ) );
        logs.flush();
    }
    assert!( dir.path().join( "2026-03-01.1.jsonl" ).exists() );
    assert_eq!( all( &logs , "2026-03-01" ).len() , 10 );
    let list = logs.days( &Query::default() , &names() ).unwrap();
    assert!( list.days[ 0 ].parts > 1 );
    assert_eq!( list.days[ 0 ].entries , 10 );
    logs.close();
}

#[test]
fn a_restart_continues_in_the_newest_part_with_room() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    logs.log( entry_on( "2026-03-01" , "before" ) );
    logs.close();
    let logs = open( dir.path() , false , 1 << 20 );
    logs.log( entry_on( "2026-03-01" , "after" ) );
    logs.flush();
    assert_eq!( std::fs::read_dir( dir.path() ).unwrap().count() , 1 );
    assert_eq!( all( &logs , "2026-03-01" ) , [ "after" , "before" ] );
    logs.close();
}

#[test]
fn a_full_queue_drops_entries_and_counts_them() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    // The writer blocks on the file lock after its first batch, so the queue fills.
    let guard = logs.inner.files_lock_for_test();
    for _ in 0..2 * QUEUE_LIMIT + 1 {
        logs.log( Entry::system( "x" ) );
    }
    drop( guard );
    assert!( logs.dropped() >= 1 );
    logs.close();
}

#[test]
fn a_log_call_after_close_is_dropped_not_written() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    logs.close();
    logs.log( entry_on( "2026-03-01" , "late" ) );
    assert_eq!( logs.dropped() , 1 );
    assert!( std::fs::read_dir( dir.path() ).unwrap().next().is_none() );
}

#[test]
fn close_writes_everything_queued() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    for number in 0..50 {
        logs.log( entry_on( "2026-03-01" , &format!( "n{number}" ) ) );
    }
    logs.close();
    let text = std::fs::read_to_string( dir.path().join( "2026-03-01.jsonl" ) ).unwrap();
    assert_eq!( text.lines().count() , 50 );
}

#[test]
fn dropped_entries_are_reported_by_a_warning_entry() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    logs.inner.add_dropped_for_test( 3 );
    logs.log( Entry::system( "go" ) );
    logs.flush();
    let today = Time::now().date();
    let messages = all( &logs , &today );
    assert!( messages.iter().any( |msg| msg == "3 log entries dropped: the writer fell behind" ) );
    logs.close();
}

#[test]
fn the_flush_callback_runs_after_a_batch() {
    let dir = tempfile::tempdir().unwrap();
    let count = Arc::new( AtomicUsize::new( 0 ) );
    let seen = count.clone();
    let logs = Logs::open(
        LogSettings {
            dir: dir.path().to_path_buf(),
            key: Key::random(),
            encrypt: false,
            max_file_bytes: 1 << 20,
        },
        move || {
            seen.fetch_add( 1 , Ordering::Relaxed );
        },
    )
    .unwrap();
    logs.log( Entry::system( "x" ) );
    logs.flush();
    assert!( count.load( Ordering::Relaxed ) >= 1 );
    logs.close();
}

#[test]
fn paging_goes_newest_first_with_a_next_position() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    for number in 0..7 {
        logs.log( entry_on( "2026-03-01" , &format!( "m{number}" ) ) );
    }
    logs.flush();
    let first = logs.read_day( "2026-03-01" , &Query::default() , &names() , None , 3 ).unwrap();
    let messages: Vec<_> = first.entries.iter().map( |r| r.entry.msg.as_str() ).collect();
    assert_eq!( messages , [ "m6" , "m5" , "m4" ] );
    assert_eq!( first.entries[ 0 ].pos , 6 );
    assert_eq!( first.next , Some( 4 ) );
    let second = logs.read_day( "2026-03-01" , &Query::default() , &names() , first.next , 3 ).unwrap();
    let messages: Vec<_> = second.entries.iter().map( |r| r.entry.msg.as_str() ).collect();
    assert_eq!( messages , [ "m3" , "m2" , "m1" ] );
    let last = logs.read_day( "2026-03-01" , &Query::default() , &names() , second.next , 3 ).unwrap();
    assert_eq!( last.entries.len() , 1 );
    assert_eq!( last.next , None );
    logs.close();
}

#[test]
fn a_malformed_date_is_bad_day() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    let err = logs.read_day( "../x" , &Query::default() , &names() , None , 10 ).unwrap_err();
    assert!( matches!( err , LogError::BadDay ) );
    assert_eq!( err.refusal().unwrap().status , 400 );
    logs.close();
}

#[test]
fn search_leaves_out_days_with_no_match_and_counts_matches() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    logs.log( entry_on( "2026-03-01" , "needle here" ) );
    logs.log( entry_on( "2026-03-01" , "needle again" ) );
    logs.log( entry_on( "2026-03-02" , "nothing" ) );
    logs.flush();
    let list = logs.days( &Query::parse( "needle" ) , &names() ).unwrap();
    assert_eq!( list.days.len() , 1 );
    assert_eq!( list.days[ 0 ].date , "2026-03-01" );
    assert_eq!( list.days[ 0 ].matches , Some( 2 ) );
    let all_days = logs.days( &Query::default() , &names() ).unwrap();
    assert_eq!( all_days.days.len() , 2 );
    assert_eq!( all_days.days[ 0 ].date , "2026-03-02" );
    assert_eq!( all_days.days[ 0 ].matches , None );
    logs.close();
}

#[test]
fn the_list_counts_error_entries() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    let mut failed = entry_on( "2026-03-01" , "boom" );
    failed.level = Level::Error;
    logs.log( failed );
    logs.log( entry_on( "2026-03-01" , "fine" ) );
    logs.flush();
    let list = logs.days( &Query::default() , &names() ).unwrap();
    assert_eq!( ( list.days[ 0 ].entries , list.days[ 0 ].errors ) , ( 2 , 1 ) );
    logs.close();
}

#[test]
fn the_download_is_plain_lines_oldest_first_with_ip_names() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , true , 1 << 20 );
    for ( number , ip ) in [ "10.0.0.5" , "10.0.0.6" ].iter().enumerate() {
        let mut entry = entry_on( "2026-03-01" , &format!( "m{number}" ) );
        entry.ip = ip.to_string();
        logs.log( entry );
    }
    logs.flush();
    let names = IpNames::new( &[ ( "10.0.0.5".to_string() , "Office".to_string() ) ] );
    let mut out = Vec::new();
    logs.download( "2026-03-01" , &names , &mut out ).unwrap();
    let lines: Vec<serde_json::Value> =
        String::from_utf8( out ).unwrap().lines().map( |l| serde_json::from_str( l ).unwrap() ).collect();
    assert_eq!( lines[ 0 ][ "msg" ] , "m0" );
    assert_eq!( lines[ 0 ][ "ip_name" ] , "Office" );
    assert!( lines[ 1 ].get( "ip_name" ).is_none() );
    logs.close();
}

#[test]
fn names_are_added_on_reading_and_never_written() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    let mut entry = entry_on( "2026-03-01" , "x" );
    entry.ip = "10.0.0.5".into();
    logs.log( entry );
    logs.flush();
    let text = std::fs::read_to_string( dir.path().join( "2026-03-01.jsonl" ) ).unwrap();
    assert!( !text.contains( "ip_name" ) );
    let names = IpNames::new( &[ ( "10.0.0.0/24".to_string() , "Office".to_string() ) ] );
    let page = logs.read_day( "2026-03-01" , &Query::default() , &names , None , 10 ).unwrap();
    assert_eq!( page.entries[ 0 ].ip_name.as_deref() , Some( "Office" ) );
    logs.close();
}

#[test]
fn lines_that_do_not_open_are_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    logs.log( entry_on( "2026-03-01" , "good" ) );
    logs.flush();
    let path = dir.path().join( "2026-03-01.jsonl" );
    let mut text = std::fs::read_to_string( &path ).unwrap();
    text.push_str( "not json at all\n" );
    text.push_str( &"a".repeat( 2 << 20 ) );
    text.push( '\n' );
    std::fs::write( &path , text ).unwrap();
    assert_eq!( all( &logs , "2026-03-01" ) , [ "good" ] );
    logs.close();
}

#[test]
fn today_cannot_be_deleted_but_another_day_can() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 300 );
    for number in 0..6 {
        logs.log( entry_on( "2020-01-01" , &format!( "m{number}" ) ) );
        logs.flush();
    }
    logs.log( Entry::system( "today" ) );
    logs.flush();
    let today = Time::now().date();
    assert!( matches!( logs.delete_day( &today ) , Err( LogError::Today ) ) );
    logs.delete_day( "2020-01-01" ).unwrap();
    assert!(
        std::fs::read_dir( dir.path() ).unwrap().all( |file| !file
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with( "2020" ) )
    );
    logs.close();
}

fn retention( days: i64 , max_mb: u64 , compress: i64 ) -> Retention {
    Retention {
        retention_days: days,
        max_total_bytes: max_mb * 1024 * 1024,
        compress_after_days: compress,
    }
}

#[test]
fn prune_deletes_days_past_retention_and_never_today() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    logs.log( entry_on( "2020-01-01" , "old" ) );
    logs.log( Entry::system( "today" ) );
    logs.flush();
    let result = logs.prune( retention( 30 , 500 , 0 ) ).unwrap();
    assert_eq!( result.deleted , 1 );
    assert!( result.bytes_after < result.bytes_before );
    let list = logs.days( &Query::default() , &names() ).unwrap();
    assert_eq!( list.days.len() , 1 );
    assert_eq!( list.days[ 0 ].date , Time::now().date() );
    logs.close();
}

#[test]
fn prune_gzips_finished_days_and_they_still_read() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , true , 300 );
    let yesterday = Time::now().plus_days( -1 ).date();
    for number in 0..6 {
        logs.log( entry_on( &yesterday , &format!( "m{number}" ) ) );
        logs.flush();
    }
    let result = logs.prune( retention( 30 , 500 , 1 ) ).unwrap();
    assert_eq!( result.compressed , 1 );
    let names_on_disk: Vec<String> = std::fs::read_dir( dir.path() )
        .unwrap()
        .map( |file| file.unwrap().file_name().to_string_lossy().into_owned() )
        .collect();
    assert!( names_on_disk.iter().all( |name| name.ends_with( ".jsonl.gz" ) ) , "{names_on_disk:?}" );
    assert_eq!( all( &logs , &yesterday ).len() , 6 );
    let list = logs.days( &Query::default() , &names() ).unwrap();
    assert!( list.days[ 0 ].compressed );
    // A second prune has nothing left to compress.
    assert_eq!( logs.prune( retention( 30 , 500 , 1 ) ).unwrap().compressed , 0 );
    logs.close();
}

#[test]
fn compress_after_zero_never_compresses() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    logs.log( entry_on( &Time::now().plus_days( -3 ).date() , "x" ) );
    logs.flush();
    assert_eq!( logs.prune( retention( 30 , 500 , 0 ) ).unwrap().compressed , 0 );
    logs.close();
}

#[test]
fn prune_deletes_the_oldest_day_while_over_the_size_limit() {
    let dir = tempfile::tempdir().unwrap();
    let logs = open( dir.path() , false , 1 << 20 );
    let ( older , newer ) = ( Time::now().plus_days( -3 ).date() , Time::now().plus_days( -2 ).date() );
    for day in [ &older , &newer ] {
        for _ in 0..3 {
            let mut entry = entry_on( day , "padding" );
            entry.detail = Some( serde_json::json!( { "pad": "x".repeat( 200_000 ) } ) );
            logs.log( entry );
        }
    }
    logs.flush();
    // About 1.2 MB is on disk; a limit of 1 MB keeps only the newest day.
    let result = logs.prune( retention( 30 , 1 , 0 ) ).unwrap();
    assert_eq!( result.deleted , 1 );
    let list = logs.days( &Query::default() , &names() ).unwrap();
    assert_eq!( list.days.len() , 1 );
    assert_eq!( list.days[ 0 ].date , newer );
    logs.close();
}

fn event( action: &str ) -> ClientEvent {
    ClientEvent { action: action.into() , ..ClientEvent::default() }
}

fn batch( tab: &str , events: Vec<ClientEvent> ) -> ClientBatch {
    ClientBatch { tab: tab.into() , events }
}

#[test]
fn only_the_listed_actions_are_kept() {
    let events = [ "session_start" , "nav" , "click" , "submit" , "undo" , "redo" , "error" , "fetch_fail" ]
        .map( event )
        .into_iter()
        .chain( [ event( "hack" ) , event( "" ) ] )
        .collect();
    assert_eq!( bound_events( batch( "t" , events ) ).len() , 8 );
}

#[test]
fn a_call_keeps_at_most_50_events() {
    let events = ( 0..80 ).map( |_| event( "click" ) ).collect();
    assert_eq!( bound_events( batch( "t" , events ) ).len() , 50 );
}

#[test]
fn error_and_fetch_fail_are_level_error() {
    let kept = bound_events( batch( "t" , vec![ event( "error" ) , event( "fetch_fail" ) , event( "nav" ) ] ) );
    let levels: Vec<_> = kept.iter().map( |entry| entry.level ).collect();
    assert_eq!( levels , [ Level::Error , Level::Error , Level::Info ] );
    assert!( kept.iter().all( |entry| entry.kind == Kind::Ui ) );
}

#[test]
fn client_fields_are_cut_to_their_bounds() {
    let long = "é".repeat( 500 );
    let mut big = event( "click" );
    big.screen = long.clone();
    big.target = long.clone();
    big.at = long.clone();
    big.fields = ( 0..40 ).map( |_| long.clone() ).collect();
    let kept = bound_events( batch( &long , vec![ big ] ) );
    let ui = kept[ 0 ].ui.as_ref().unwrap();
    assert_eq!( ui.screen.chars().count() , 120 );
    assert_eq!( ui.target.chars().count() , 120 );
    assert_eq!( ui.at.chars().count() , 40 );
    assert_eq!( ui.fields.len() , 30 );
    assert!( ui.fields.iter().all( |field| field.chars().count() == 60 ) );
    assert_eq!( kept[ 0 ].detail.as_ref().unwrap()[ "tab" ].as_str().unwrap().chars().count() , 32 );
}

#[test]
fn detail_is_kept_when_small_with_strings_cut_and_dropped_when_big() {
    let mut small = event( "click" );
    small.detail = Some( serde_json::json!( { "note": "x".repeat( 500 ) , "n": 1 } ) );
    let mut big = event( "click" );
    big.detail = Some( serde_json::json!( { "items": vec![ "y".repeat( 200 ); 20 ] } ) );
    let kept = bound_events( batch( "t" , vec![ small , big ] ) );
    let detail = kept[ 0 ].ui.as_ref().unwrap().detail.as_ref().unwrap();
    assert_eq!( detail[ "note" ].as_str().unwrap().len() , 200 );
    assert!( kept[ 1 ].ui.as_ref().unwrap().detail.is_none() );
}

#[test]
fn client_is_read_only_from_session_start() {
    let device = Some( serde_json::json!( { "screen": "800x600" } ) );
    let mut start = event( "session_start" );
    start.client = device.clone();
    let mut click = event( "click" );
    click.client = device;
    let kept = bound_events( batch( "t" , vec![ start , click ] ) );
    assert!( kept[ 0 ].client.is_some() );
    assert!( kept[ 1 ].client.is_none() );
}

#[test]
fn an_account_may_send_600_events_a_minute_and_the_window_slides() {
    let budget = EventBudget::default();
    assert_eq!( budget.take( 1 , 400 , 0 ) , 400 );
    assert_eq!( budget.take( 1 , 400 , 10_000 ) , 200 );
    assert_eq!( budget.take( 1 , 10 , 20_000 ) , 0 );
    assert_eq!( budget.take( 2 , 10 , 20_000 ) , 10 );
    // The first 400 have left the minute.
    assert_eq!( budget.take( 1 , 500 , 60_000 ) , 400 );
}

#[test]
fn a_request_entry_is_an_error_for_5xx_and_a_warning_for_4xx() {
    let make = |status| {
        Entry::request( RequestInfo { status , method: "GET".into() , ..RequestInfo::default() } )
    };
    assert_eq!( ( make( 200 ).kind , make( 200 ).level ) , ( Kind::Request , Level::Info ) );
    assert_eq!( ( make( 404 ).kind , make( 404 ).level ) , ( Kind::Request , Level::Warn ) );
    assert_eq!( ( make( 500 ).kind , make( 500 ).level ) , ( Kind::Error , Level::Error ) );
    assert_eq!( ( make( 503 ).kind , make( 503 ).level ) , ( Kind::Error , Level::Error ) );
}

#[test]
fn what_does_not_apply_is_left_out_of_the_line() {
    let json = serde_json::to_string( &Entry::system( "started" ) ).unwrap();
    for left_out in
        [ "request_id" , "actor" , "\"ip\"" , "\"ua\"" , "request" , "\"ui\"" , "client" , "detail" ]
    {
        assert!( !json.contains( left_out ) , "{left_out}" );
    }
    assert!( json.contains( "\"kind\":\"system\"" ) && json.contains( "\"level\":\"info\"" ) );
}

#[test]
fn an_admin_entry_detail_carries_the_actor() {
    let actor = Actor {
        user_id: 3,
        name: "Ana".into(),
        method: "api_key".into(),
        key_id: "k1".into(),
        key_name: "ci".into(),
        ..Actor::default()
    };
    let entry = Entry::new( Kind::Admin , Level::Info , "key made" )
        .with_actor( actor )
        .with_detail( serde_json::json!( { "key_id": "k2" } ) );
    let detail = entry.detail.unwrap();
    assert_eq!( detail[ "key_id" ] , "k2" );
    assert_eq!( detail[ "actor_user_id" ] , 3 );
    assert_eq!( detail[ "actor_name" ] , "Ana" );
    assert_eq!( detail[ "actor_key_id" ] , "k1" );
    assert_eq!( detail[ "actor_key_name" ] , "ci" );
}

#[test]
fn user_agent_and_message_are_capped() {
    let entry = Entry::new( Kind::System , Level::Info , "m".repeat( 900 ) )
        .with_origin( "1.2.3.4" , &"u".repeat( 900 ) );
    assert_eq!( entry.msg.len() , 500 );
    assert_eq!( entry.ua.len() , 300 );
}

use std::collections::HashMap;
use std::sync::atomic::AtomicU32;

use tokio::sync::Notify;

use super::*;

#[derive( Default )]
struct Fake {
    records: Mutex<HashMap<String , Record>>,
    /// What was saved, in order: `(name, runs, finished?)`.
    saves: Mutex<Vec<( String , u64 , bool )>>,
    failures: Mutex<Vec<( String , String )>>,
    changes: AtomicU32,
}

impl Host for Fake {
    fn load( &self , name: &str ) -> Result<Option<Record>> {
        Ok( lock( &self.records ).get( name ).cloned() )
    }

    fn save( &self , record: &Record ) -> Result<()> {
        lock( &self.saves ).push( (
            record.name.clone(),
            record.runs,
            record.last_finished.is_some_and( |done| Some( done ) >= record.last_started ),
        ) );
        lock( &self.records ).insert( record.name.clone() , record.clone() );
        Ok( () )
    }

    fn changed( &self ) {
        self.changes.fetch_add( 1 , Ordering::SeqCst );
    }

    fn failed( &self , name: &str , error: &str ) {
        lock( &self.failures ).push( ( name.to_string() , error.to_string() ) );
    }
}

fn job( name: &str , interval_seconds: u64 , run: Run ) -> Def {
    Def { name: name.into() , interval: Duration::from_secs( interval_seconds ) , run , wake: None }
}

fn says( note: &'static str ) -> Run {
    Arc::new( move || Box::pin( async move { Ok( note.to_string() ) } ) )
}

/// A job that holds until it is let go.
fn held() -> ( Run , Arc<Notify> , Arc<Notify> ) {
    let ( started , release ) = ( Arc::new( Notify::new() ) , Arc::new( Notify::new() ) );
    let run: Run = {
        let ( started , release ) = ( started.clone() , release.clone() );
        Arc::new( move || {
            let ( started , release ) = ( started.clone() , release.clone() );
            Box::pin( async move {
                started.notify_one();
                release.notified().await;
                Ok( "done".to_string() )
            } )
        } )
    };
    ( run , started , release )
}

async fn until( what: &str , mut ready: impl FnMut() -> bool ) {
    for _ in 0..400 {
        if ready() {
            return;
        }
        tokio::time::sleep( Duration::from_millis( 10 ) ).await;
    }
    panic!( "gave up waiting for {what}" );
}

fn status_of( jobs: &Jobs , name: &str ) -> Status {
    jobs.status().into_iter().find( |row| row.name == name ).expect( "a job of that name" )
}

#[tokio::test]
async fn a_job_that_never_ran_is_due_at_the_first_tick_and_is_recorded() {
    let host = Arc::new( Fake::default() );
    let jobs = Jobs::new();
    jobs.start( host.clone() , vec![ job( "hourly" , 3600 , says( "all well" ) ) ] );
    until( "the first run" , || status_of( &jobs , "hourly" ).last_ok == Some( true ) ).await;
    let row = status_of( &jobs , "hourly" );
    assert_eq!( ( row.runs , row.last_note.as_str() , row.running ) , ( 1 , "all well" , false ) );
    assert!( row.last_success.is_some() && row.last_failure.is_none() );
    assert!( row.next_due > Time::now().plus_seconds( 3500 ) );
    assert!( jobs.stop( Duration::from_secs( 1 ) ).await );
}

#[tokio::test]
async fn the_start_is_saved_before_the_job_runs() {
    let host = Arc::new( Fake::default() );
    let seen = Arc::new( Mutex::new( Vec::new() ) );
    let run: Run = {
        let ( host , seen ) = ( host.clone() , seen.clone() );
        Arc::new( move || {
            let ( host , seen ) = ( host.clone() , seen.clone() );
            Box::pin( async move {
                *lock( &seen ) = lock( &host.saves ).clone();
                Ok( String::new() )
            } )
        } )
    };
    let jobs = Jobs::new();
    jobs.start( host.clone() , vec![ job( "early" , 3600 , run ) ] );
    until( "the run" , || status_of( &jobs , "early" ).last_ok.is_some() ).await;
    assert_eq!( *lock( &seen ) , vec![ ( "early".to_string() , 1 , false ) ] );
    let saves = lock( &host.saves ).clone();
    assert_eq!( saves , vec![ ( "early".to_string() , 1 , false ) , ( "early".to_string() , 1 , true ) ] );
    jobs.stop( Duration::from_secs( 1 ) ).await;
}

#[tokio::test]
async fn a_job_that_is_running_is_refused_not_queued() {
    let ( run , started , release ) = held();
    let jobs = Jobs::new();
    jobs.start( Arc::new( Fake::default() ) , vec![ job( "slow" , 3600 , run ) ] );
    started.notified().await;
    assert_eq!( jobs.run_now( "slow" ) , Err( RunError::Running ) );
    assert!( status_of( &jobs , "slow" ).running );
    release.notify_one();
    until( "the end" , || !status_of( &jobs , "slow" ).running ).await;
    assert_eq!( status_of( &jobs , "slow" ).runs , 1 );
    assert_eq!( jobs.run_now( "slow" ) , Ok( () ) );
    started.notified().await;
    release.notify_one();
    jobs.stop( Duration::from_secs( 1 ) ).await;
}

#[tokio::test]
async fn a_name_nobody_registered_is_unknown() {
    let jobs = Jobs::new();
    jobs.start( Arc::new( Fake::default() ) , vec![] );
    assert_eq!( jobs.run_now( "nothing" ) , Err( RunError::Unknown ) );
    jobs.stop( Duration::from_secs( 1 ) ).await;
}

#[tokio::test]
async fn a_panic_is_a_failed_run_and_the_scheduler_goes_on() {
    let host = Arc::new( Fake::default() );
    let broken: Run = Arc::new( || Box::pin( async { panic!( "it broke" ) } ) );
    let jobs = Jobs::new();
    jobs.start( host.clone() , vec![ job( "broken" , 3600 , broken ) , job( "fine" , 3600 , says( "ok" ) ) ] );
    until( "both" , || {
        status_of( &jobs , "broken" ).last_ok.is_some() && status_of( &jobs , "fine" ).last_ok.is_some()
    } )
    .await;
    let row = status_of( &jobs , "broken" );
    assert_eq!( row.last_ok , Some( false ) );
    assert!( row.last_error.contains( "panic: it broke" ) , "{}" , row.last_error );
    assert!( row.last_failure.is_some() && row.last_success.is_none() );
    assert_eq!( status_of( &jobs , "fine" ).last_ok , Some( true ) );
    until( "the failure hook" , || !lock( &host.failures ).is_empty() ).await;
    assert_eq!( lock( &host.failures )[ 0 ].0 , "broken" );
    jobs.stop( Duration::from_secs( 1 ) ).await;
}

#[tokio::test]
async fn an_error_is_recorded_with_its_text() {
    let failing: Run = Arc::new( || Box::pin( async { Err( anyhow::anyhow!( "disk is full" ) ) } ) );
    let jobs = Jobs::new();
    jobs.start( Arc::new( Fake::default() ) , vec![ job( "failing" , 3600 , failing ) ] );
    until( "the run" , || status_of( &jobs , "failing" ).last_ok.is_some() ).await;
    let row = status_of( &jobs , "failing" );
    assert_eq!(
        ( row.last_ok , row.last_error.as_str() , row.last_note.as_str() ),
        ( Some( false ) , "disk is full" , "" )
    );
    jobs.stop( Duration::from_secs( 1 ) ).await;
}

#[test]
#[should_panic( expected = "registered twice" )]
fn a_name_registered_twice_stops_the_start() {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on( async {
        let jobs = Jobs::new();
        jobs.start(
            Arc::new( Fake::default() ),
            vec![ job( "same" , 60 , says( "a" ) ) , job( "same" , 60 , says( "b" ) ) ],
        );
    } );
}

#[tokio::test]
async fn a_start_without_a_finish_is_interrupted_unless_the_job_is_running() {
    let host = Arc::new( Fake::default() );
    let mut dead = Record::new( "crashed" );
    dead.runs = 4;
    dead.last_started = Some( Time::now().plus_seconds( -10 ) );
    lock( &host.records ).insert( "crashed".into() , dead );
    let ( run , started , release ) = held();
    let jobs = Jobs::new();
    // Not due yet, so the scheduler leaves it alone.
    jobs.start( host , vec![ job( "crashed" , 3600 , run ) ] );
    tokio::time::sleep( Duration::from_millis( 50 ) ).await;
    let row = status_of( &jobs , "crashed" );
    assert!( row.interrupted && !row.running && row.runs == 4 );
    jobs.run_now( "crashed" ).unwrap();
    started.notified().await;
    let row = status_of( &jobs , "crashed" );
    assert!( row.running && !row.interrupted );
    release.notify_one();
    jobs.stop( Duration::from_secs( 1 ) ).await;
}

#[tokio::test]
async fn due_times_survive_a_restart() {
    let host = Arc::new( Fake::default() );
    let mut record = Record::new( "kept" );
    record.last_started = Some( Time::now().plus_seconds( -60 ) );
    record.runs = 9;
    lock( &host.records ).insert( "kept".into() , record );
    let jobs = Jobs::new();
    jobs.start( host , vec![ job( "kept" , 3600 , says( "ran" ) ) ] );
    tokio::time::sleep( Duration::from_millis( 100 ) ).await;
    let row = status_of( &jobs , "kept" );
    assert_eq!( ( row.runs , row.last_note.as_str() ) , ( 9 , "" ) );
    jobs.stop( Duration::from_secs( 1 ) ).await;
}

#[test]
fn due_means_never_started_or_an_interval_ago_or_a_clock_set_back() {
    let slot = |last: Option<Time>| Slot {
        interval: Duration::from_secs( 60 ),
        run: says( "" ),
        running: false,
        again: false,
        record: Record { last_started: last , ..Record::default() },
    };
    let now = Time::now();
    assert!( slot( None ).is_due( now ) );
    assert!( !slot( Some( now.plus_seconds( -30 ) ) ).is_due( now ) );
    assert!( slot( Some( now.plus_seconds( -60 ) ) ).is_due( now ) );
    // A tick that lands a moment before the interval is up still counts.
    assert!( slot( Some( now.plus_seconds( -59 ) ) ).is_due( now ) );
    assert!( slot( Some( now.plus_seconds( 5 ) ) ).is_due( now ) );
}

#[tokio::test]
async fn a_wake_runs_the_job_and_one_during_a_run_runs_it_once_more() {
    static WOKEN: Notify = Notify::const_new();
    fn wake() -> BoxFuture<'static , ()> {
        Box::pin( WOKEN.notified() )
    }
    let ( run , started , release ) = held();
    let jobs = Jobs::new();
    let mut def = job( "sender" , 3600 , run );
    def.wake = Some( wake );
    jobs.start( Arc::new( Fake::default() ) , vec![ def ] );
    started.notified().await; // the first tick
    WOKEN.notify_one();
    tokio::time::sleep( Duration::from_millis( 50 ) ).await;
    release.notify_one();
    // The wake came during the run: it runs again.
    started.notified().await;
    assert_eq!( status_of( &jobs , "sender" ).runs , 2 );
    release.notify_one();
    until( "the end" , || !status_of( &jobs , "sender" ).running ).await;
    assert_eq!( status_of( &jobs , "sender" ).runs , 2 );
    jobs.stop( Duration::from_secs( 1 ) ).await;
}

#[tokio::test]
async fn stopping_waits_for_a_running_job_but_only_so_long() {
    let ( run , started , release ) = held();
    let jobs = Jobs::new();
    jobs.start( Arc::new( Fake::default() ) , vec![ job( "stuck" , 3600 , run ) ] );
    started.notified().await;
    let begun = std::time::Instant::now();
    assert!( !jobs.stop( Duration::from_millis( 200 ) ).await );
    assert!( begun.elapsed() < Duration::from_secs( 2 ) );
    assert_eq!( jobs.run_now( "stuck" ) , Err( RunError::Running ) , "nothing starts after a stop" );
    release.notify_one();
    until( "the end" , || jobs.running() == 0 ).await;
}

#[tokio::test]
async fn stopping_an_idle_registry_is_at_once() {
    let jobs = Jobs::new();
    jobs.start( Arc::new( Fake::default() ) , vec![ job( "quick" , 3600 , says( "x" ) ) ] );
    until( "the run" , || status_of( &jobs , "quick" ).last_ok.is_some() ).await;
    let begun = std::time::Instant::now();
    assert!( jobs.stop( STOP_WAIT ).await );
    assert!( begun.elapsed() < Duration::from_millis( 500 ) );
}

#[tokio::test]
async fn the_pages_hear_after_the_start_and_after_the_finish() {
    let host = Arc::new( Fake::default() );
    let jobs = Jobs::new();
    jobs.start( host.clone() , vec![ job( "heard" , 3600 , says( "x" ) ) ] );
    until( "the run" , || status_of( &jobs , "heard" ).last_ok.is_some() ).await;
    until( "both changes" , || host.changes.load( Ordering::SeqCst ) >= 2 ).await;
    jobs.stop( Duration::from_secs( 1 ) ).await;
}

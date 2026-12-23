//! The socket protocol, end to end: the framing, the permissions, and the
//! client against a server answering with a fake backend.

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use super::http::{ MAX_BODY , Reply , Request };
use super::server::{ Handler , serve_one };
use super::{ dispatch , start };
use crate::config::Layout;
use crate::errors::{ Result , not_found };
use crate::manage::backend::*;

/// A backend that knows a few accounts and refuses the rest.
struct Fake {
    scope: String,
}

fn row( id: u64 , name: &str ) -> UserRow {
    UserRow {
        id,
        display_name: name.into(),
        role: "user".into(),
        disabled: false,
        owner: id == 1,
        kind: "person".into(),
    }
}

fn nope<T>() -> Result<T> {
    Err( anyhow::anyhow!( "not in the fake" ) )
}

impl Backend for Fake {
    fn route( &self ) -> String {
        "fake".into()
    }
    fn health( &self ) -> Result<Health> {
        Ok( Health { project_name: self.scope.clone() , app_dir: "/x".into() } )
    }
    fn instances( &self ) -> Result<Vec<InstanceRow>> {
        Ok( vec![ InstanceRow { iid: "y".into() , name: "Team".into() , status: "active".into() } ] )
    }
    fn users( &self ) -> Result<Vec<UserRow>> {
        Ok( vec![ row( 1 , "Ann" ) , row( 2 , "Bob" ) ] )
    }
    fn create_user( &self , name: &str , role: &str , link: LinkAsk ) -> Result<LoginMade> {
        Ok( LoginMade {
            user: row( 3 , name ),
            credential: format!( "{}.{role}" , self.scope ),
            max_uses: link.max_uses.map( |uses| uses as u32 ),
            expires_at: None,
        } )
    }
    fn reissue_login( &self , user_id: u64 , _: LinkAsk ) -> Result<LoginMade> {
        Err( not_found( format!( "no user with id {user_id}" ) ).into() )
    }
    fn set_disabled( &self , user_id: u64 , disabled: bool ) -> Result<UserRow> {
        Ok( UserRow { disabled , ..row( user_id , "Bob" ) } )
    }
    fn revoke_access( &self , _: u64 ) -> Result<Ended> {
        Ok( Ended { sessions: 2 , login_links: 1 , api_keys: 0 , passwords: 0 } )
    }
    // >>> feature:two_factor
    fn reset_two_factor( &self , _: u64 ) -> Result<()> {
        Ok( () )
    }
    // <<< feature:two_factor
    fn delete_user( &self , _: u64 ) -> Result<Ended> {
        nope()
    }
    fn transfer_owner( &self , user_id: u64 ) -> Result<UserRow> {
        Ok( row( user_id , "Bob" ) )
    }
    fn keys( &self , user_id: Option<u64> ) -> Result<Vec<KeyRow>> {
        Ok( vec![ KeyRow {
            id: format!( "k{}" , user_id.unwrap_or( 0 ) ),
            user_id: 1,
            display_name: "Ann".into(),
            name: "ci".into(),
            role: "user".into(),
            status: "active".into(),
            created_at: None,
            expires_at: None,
            last_used_at: None,
        } ] )
    }
    fn create_key( &self , _: u64 , _: &str , _: &str , _: Option<i64> ) -> Result<KeyMade> {
        nope()
    }
    fn portal_connect( &self , _: &str , _: i64 ) -> Result<KeyMade> {
        nope()
    }
    fn revoke_key( &self , _: &str ) -> Result<KeyRow> {
        nope()
    }
    fn delete_key( &self , _: &str ) -> Result<KeyRow> {
        nope()
    }
    // >>> feature:invite_links
    fn create_invite( &self , _: u64 , label: &str , uses: i64 , _: i64 ) -> Result<InviteMade> {
        Ok( InviteMade {
            label: label.into(),
            places: uses as u32,
            expires_at: None,
            credential: "c.x".into(),
        } )
    }
    // <<< feature:invite_links
    fn backup( &self , ask: &BackupAsk ) -> Result<BackupDone> {
        Ok( BackupDone {
            path: ask.out.clone().unwrap_or_default(),
            bytes: 7,
            contains_key: ask.include_key,
            key_fingerprint: "f".into(),
            encrypt_at_rest: true,
        } )
    }
    fn restore_instance( &self , _: &RestoreInstanceAsk ) -> Result<InstanceRestoreDone> {
        nope()
    }
}

fn handler() -> Handler {
    Arc::new( |request: Request| dispatch( &Fake { scope: request.scope.clone() } , &request ) )
}

fn request( method: &str , path: &str , body: &str ) -> Request {
    Request {
        method: method.into(),
        path: path.into(),
        query: String::new(),
        scope: String::new(),
        body: body.as_bytes().to_vec(),
    }
}

fn text( reply: &Reply ) -> String {
    String::from_utf8_lossy( &reply.body ).to_string()
}

#[test]
fn a_request_reaches_the_operation_it_names() {
    let fake = Fake { scope: "c".into() };
    let users = dispatch( &fake , &request( "GET" , "/v1/users" , "" ) );
    assert_eq!( users.status , 200 );
    assert!( text( &users ).contains( "\"display_name\":\"Bob\"" ) );
    let made = dispatch(
        &fake,
        &request( "POST" , "/v1/users" , r#"{"display_name":"Cy","role":"admin","max_uses":0}"# ),
    );
    assert_eq!( made.status , 200 , "{}" , text( &made ) );
    assert!( text( &made ).contains( "\"credential\":\"c.admin\"" ) );
}

#[test]
fn an_empty_body_reads_as_no_fields() {
    let fake = Fake { scope: "c".into() };
    let reply = dispatch( &fake , &request( "POST" , "/v1/users/2/login-token" , "" ) );
    assert_eq!( reply.status , 404 , "{}" , text( &reply ) );
    assert_eq!( text( &reply ) , r#"{"error":"no user with id 2"}"# );
    let reply = dispatch( &fake , &request( "POST" , "/v1/users/2/revoke-access" , "" ) );
    assert_eq!( reply.status , 200 );
}

#[test]
fn a_field_that_is_not_known_is_refused() {
    let fake = Fake { scope: "c".into() };
    let reply = dispatch( &fake , &request( "POST" , "/v1/owner" , r#"{"user_id":2,"extra":1}"# ) );
    assert_eq!( reply.status , 400 );
    assert!( text( &reply ).contains( "unknown field" ) , "{}" , text( &reply ) );
    let reply = dispatch( &fake , &request( "POST" , "/v1/owner" , "not json" ) );
    assert_eq!( reply.status , 400 );
}

#[test]
fn a_wrong_method_path_or_id_is_refused() {
    let fake = Fake { scope: "c".into() };
    assert_eq!( dispatch( &fake , &request( "DELETE" , "/v1/users" , "" ) ).status , 405 );
    assert_eq!( dispatch( &fake , &request( "GET" , "/v1/owner" , "" ) ).status , 405 );
    assert_eq!( dispatch( &fake , &request( "GET" , "/v1/nothing" , "" ) ).status , 404 );
    assert_eq!( dispatch( &fake , &request( "POST" , "/v1/users/2/explode" , "" ) ).status , 404 );
    assert_eq!( dispatch( &fake , &request( "POST" , "/v1/users/x/delete" , "" ) ).status , 400 );
    assert_eq!( dispatch( &fake , &request( "POST" , "/v1/users/0/delete" , "" ) ).status , 400 );
}

#[test]
fn an_error_that_is_not_a_refusal_is_a_500_with_its_words() {
    let fake = Fake { scope: "c".into() };
    let reply = dispatch( &fake , &request( "POST" , "/v1/users/2/delete" , "{}" ) );
    assert_eq!( reply.status , 500 );
    assert_eq!( text( &reply ) , r#"{"error":"not in the fake"}"# );
}

#[test]
fn the_key_list_takes_one_user_id_and_nothing_else() {
    let fake = Fake { scope: "c".into() };
    let mut asked = request( "GET" , "/v1/api-keys" , "" );
    asked.query = "user_id=4".into();
    assert!( text( &dispatch( &fake , &asked ) ).contains( "\"id\":\"k4\"" ) );
    asked.query = "user_id=0".into();
    assert_eq!( dispatch( &fake , &asked ).status , 400 );
    asked.query = "who=4".into();
    assert_eq!( dispatch( &fake , &asked ).status , 400 );
}

#[tokio::test]
async fn one_connection_is_one_request_and_one_reply() {
    let ( mut client , server ) = tokio::io::duplex( 64 * 1024 );
    let active = Arc::new( AtomicUsize::new( 0 ) );
    let serving = tokio::spawn( serve_one( server , handler() , active.clone() ) );
    use tokio::io::{ AsyncReadExt , AsyncWriteExt };
    client
        .write_all( b"GET /v1/health HTTP/1.1\r\nHost: control\r\nX-Instance: abc\r\n\r\n" )
        .await
        .unwrap();
    let mut answer = Vec::new();
    client.read_to_end( &mut answer ).await.unwrap();
    serving.await.unwrap();
    let answer = String::from_utf8( answer ).unwrap();
    assert!( answer.starts_with( "HTTP/1.1 200 OK\r\n" ) , "{answer}" );
    // The scope header reached the handler.
    assert!( answer.contains( "\"project_name\":\"abc\"" ) , "{answer}" );
    assert_eq!( active.load( std::sync::atomic::Ordering::SeqCst ) , 0 );
}

#[tokio::test]
async fn a_body_over_64_kib_is_refused_with_413() {
    let ( mut client , server ) = tokio::io::duplex( 64 * 1024 );
    let serving = tokio::spawn( serve_one( server , handler() , Arc::default() ) );
    use tokio::io::{ AsyncReadExt , AsyncWriteExt };
    let head = format!( "POST /v1/users HTTP/1.1\r\nContent-Length: {}\r\n\r\n" , MAX_BODY + 1 );
    client.write_all( head.as_bytes() ).await.unwrap();
    let mut answer = String::new();
    client.read_to_string( &mut answer ).await.unwrap();
    serving.await.unwrap();
    assert!( answer.starts_with( "HTTP/1.1 413 " ) , "{answer}" );
}

#[tokio::test]
async fn a_client_that_says_nothing_is_dropped_after_five_seconds() {
    let ( mut client , server ) = tokio::io::duplex( 1024 );
    let serving = tokio::spawn( serve_one( server , handler() , Arc::default() ) );
    use tokio::io::AsyncReadExt;
    let mut answer = String::new();
    client.read_to_string( &mut answer ).await.unwrap();
    serving.await.unwrap();
    assert!( answer.starts_with( "HTTP/1.1 408 " ) , "{answer}" );
}

#[cfg( unix )]
mod socket {
    use std::os::unix::fs::{ FileTypeExt , PermissionsExt };
    use std::path::Path;

    use super::*;
    use crate::control::dial;

    fn layout( dir: &Path ) -> Layout {
        Layout {
            project_dir: dir.to_path_buf(),
            config_file: dir.join( "config.yaml" ),
            secret_file: dir.join( "secret.key" ),
            app_dir: dir.to_path_buf(),
            static_dir: dir.join( "static" ),
            language_file: dir.join( "language.yaml" ),
        }
    }

    /// A folder with a short path: socket paths are limited (CLI-16).
    fn folder() -> tempfile::TempDir {
        let dir = tempfile::Builder::new().prefix( "c" ).tempdir_in( "/tmp" ).unwrap();
        std::fs::set_permissions( dir.path() , std::fs::Permissions::from_mode( 0o700 ) ).unwrap();
        dir
    }

    /// The blocking client must not run on the server's own thread.
    async fn off_thread<R: Send + 'static>( work: impl FnOnce() -> R + Send + 'static ) -> R {
        tokio::task::spawn_blocking( work ).await.unwrap()
    }

    #[tokio::test( flavor = "multi_thread" )]
    async fn the_socket_is_private_answers_and_goes_away_on_close() {
        let dir = folder();
        let layout = layout( dir.path() );
        let control = start( &layout , true , handler() ).await.unwrap().unwrap();
        let path = layout.control_socket();
        let meta = std::fs::symlink_metadata( &path ).unwrap();
        assert!( meta.file_type().is_socket() );
        assert_eq!( meta.permissions().mode() & 0o777 , 0o600 );

        let asked = path.clone();
        let ( users , scoped ) = off_thread( move || {
            let client = dial( &asked , "" ).unwrap();
            let users = client.users().unwrap();
            let scoped = dial( &asked , "c" ).unwrap().health().unwrap();
            ( users , scoped )
        } )
        .await;
        assert_eq!( users.len() , 2 );
        assert_eq!( scoped.project_name , "c" );

        // A refusal comes back as its words.
        let asked = path.clone();
        let err = off_thread( move || {
            dial( &asked , "" ).unwrap().reissue_login( 9 , LinkAsk::default() ).unwrap_err().to_string()
        } )
        .await;
        assert_eq!( err , "no user with id 9" );

        // A bare request with a leftover field is refused on the wire.
        control.close().await;
        assert!( !path.exists() , "close removes the socket file" );
        let asked = path.clone();
        assert!( off_thread( move || dial( &asked , "" ).is_none() ).await );
    }

    #[tokio::test( flavor = "multi_thread" )]
    async fn a_stale_socket_file_counts_as_no_server_and_is_replaced() {
        let dir = folder();
        let layout = layout( dir.path() );
        let path = layout.control_socket();
        // What a killed server leaves: a socket file nobody listens on.
        drop( std::os::unix::net::UnixListener::bind( &path ).unwrap() );
        assert!( path.exists() );
        let asked = path.clone();
        assert!( off_thread( move || dial( &asked , "" ).is_none() ).await );
        let control = start( &layout , true , handler() ).await.unwrap().unwrap();
        let asked = path.clone();
        assert!( off_thread( move || dial( &asked , "" ).is_some() ).await );
        control.close().await;
        assert!( !path.exists() );
    }

    #[tokio::test]
    async fn a_file_that_is_not_a_socket_is_never_removed() {
        let dir = folder();
        let layout = layout( dir.path() );
        let path = layout.control_socket();
        std::fs::write( &path , "precious" ).unwrap();
        let err = start( &layout , true , handler() ).await.err().unwrap().to_string();
        assert!( err.contains( "not a socket" ) , "{err}" );
        assert_eq!( std::fs::read_to_string( &path ).unwrap() , "precious" );
    }

    #[tokio::test]
    async fn a_path_too_long_for_the_kernel_is_refused_with_advice() {
        let dir = folder();
        let long = dir.path().join( "x".repeat( 120 ) );
        std::fs::create_dir( &long ).unwrap();
        let err = start( &layout( &long ) , true , handler() ).await.err().unwrap().to_string();
        assert!( err.contains( "server.app_dir" ) && err.contains( "103" ) , "{err}" );
    }

    #[tokio::test]
    async fn the_socket_off_opens_nothing() {
        let dir = folder();
        let layout = layout( dir.path() );
        assert!( start( &layout , false , handler() ).await.unwrap().is_none() );
        assert!( !layout.control_socket().exists() );
    }

    #[tokio::test( flavor = "multi_thread" )]
    async fn a_dropped_control_removes_the_file() {
        let dir = folder();
        let layout = layout( dir.path() );
        let control = start( &layout , true , handler() ).await.unwrap().unwrap();
        drop( control );
        assert!( !layout.control_socket().exists() );
    }
}

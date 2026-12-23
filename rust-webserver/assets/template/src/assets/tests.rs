use super::*;

fn site() -> ( tempfile::TempDir , Assets ) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all( root.join( "css" ) ).unwrap();
    std::fs::create_dir_all( root.join( ".well-known" ) ).unwrap();
    std::fs::write(
        root.join( "index.html" ),
        r#"<section data-view="users" data-path="/admin/users"></section>
           <section data-path="/account"></section><section data-path="/Bad_Path"></section>"#,
    )
    .unwrap();
    std::fs::write( root.join( "docs.html" ) , "<h1>docs</h1>" ).unwrap();
    std::fs::write( root.join( "css/style.css" ) , "body{}".repeat( 100 ) ).unwrap();
    std::fs::write( root.join( "logo.png" ) , [ 0x89 , b'P' , b'N' , b'G' ] ).unwrap();
    std::fs::write( root.join( ".env" ) , "SECRET=1" ).unwrap();
    std::fs::write( root.join( ".well-known/security.txt" ) , "Contact: x" ).unwrap();
    let assets = Assets::new( Some( root ) );
    ( dir , assets )
}

fn plain() -> Conditions<'static> {
    Conditions::default()
}

fn gzip_ok() -> Conditions<'static> {
    Conditions { accept_encoding: "gzip, deflate" , if_none_match: "" }
}

#[test]
fn a_text_asset_is_never_stale_and_carries_a_weak_tag() {
    let ( _dir , assets ) = site();
    let reply = assets.serve( "/css/style.css" , &plain() ).unwrap();
    assert_eq!( reply.status , 200 );
    assert_eq!( reply.header( "Cache-Control" ) , Some( "private, no-cache" ) );
    assert_eq!( reply.header( "Vary" ) , Some( "Accept-Encoding" ) );
    assert_eq!( reply.header( "Content-Type" ) , Some( "text/css; charset=utf-8" ) );
    let tag = reply.header( "ETag" ).unwrap();
    assert!( tag.starts_with( "W/\"" ) && tag.len() == 3 + 16 + 1 , "{tag}" );
}

#[test]
fn an_unchanged_text_asset_is_a_304_with_no_body() {
    let ( _dir , assets ) = site();
    let tag = assets.serve( "/css/style.css" , &plain() ).unwrap().header( "ETag" ).unwrap().to_string();
    let conditions = Conditions { accept_encoding: "gzip" , if_none_match: &tag };
    let reply = assets.serve( "/css/style.css" , &conditions ).unwrap();
    assert_eq!( reply.status , 304 );
    assert!( reply.body.is_empty() );
    let strong = Conditions { if_none_match: "\"nope\", *" , ..conditions };
    assert_eq!( assets.serve( "/css/style.css" , &strong ).unwrap().status , 304 );
}

#[test]
fn a_changed_file_is_sent_again_on_the_next_load() {
    let ( dir , assets ) = site();
    let first = assets.serve( "/css/style.css" , &plain() ).unwrap();
    std::fs::write( dir.path().join( "css/style.css" ) , "a{}" ).unwrap();
    let conditions =
        Conditions { accept_encoding: "" , if_none_match: first.header( "ETag" ).unwrap() };
    let second = assets.serve( "/css/style.css" , &conditions ).unwrap();
    assert_eq!( second.status , 200 );
    assert_eq!( &second.body[ .. ] , b"a{}" );
}

#[test]
fn gzip_is_used_only_when_accepted() {
    let ( _dir , assets ) = site();
    let reply = assets.serve( "/css/style.css" , &gzip_ok() ).unwrap();
    assert_eq!( reply.header( "Content-Encoding" ) , Some( "gzip" ) );
    assert!( reply.body.len() < 600 );
    let mut text = String::new();
    std::io::Read::read_to_string( &mut flate2::read::GzDecoder::new( &reply.body[ .. ] ) , &mut text )
        .unwrap();
    assert_eq!( text , "body{}".repeat( 100 ) );
    let refused = Conditions { accept_encoding: "gzip;q=0" , if_none_match: "" };
    assert_eq!( assets.serve( "/css/style.css" , &refused ).unwrap().header( "Content-Encoding" ) , None );
    assert_eq!( assets.serve( "/css/style.css" , &plain() ).unwrap().header( "Content-Encoding" ) , None );
}

#[test]
fn other_files_are_cached_for_a_week_and_not_gzipped() {
    let ( _dir , assets ) = site();
    let reply = assets.serve( "/logo.png" , &gzip_ok() ).unwrap();
    assert_eq!( reply.header( "Cache-Control" ) , Some( "public, max-age=604800" ) );
    assert_eq!( reply.header( "Vary" ) , Some( "Accept-Encoding" ) );
    assert_eq!( reply.header( "Content-Encoding" ) , None );
    assert_eq!( reply.header( "ETag" ) , None );
    assert_eq!( reply.header( "Content-Type" ) , Some( "image/png" ) );
}

#[test]
fn dotfiles_and_parent_segments_are_refused() {
    let ( _dir , assets ) = site();
    for path in
        [ "/.env" , "/css/../.env" , "/../etc/passwd" , "/css/..%2f" , "/.git/config" , "/a/./.env" ]
    {
        assert!( assets.serve( path , &plain() ).is_none() , "{path}" );
    }
    assert!( assets.serve( "/.well-known/security.txt" , &plain() ).is_some() );
    assert_eq!( resolve( "/x/.well-known/a" ) , None );
}

#[test]
fn a_link_pointing_out_of_the_tree_is_refused() {
    let ( dir , assets ) = site();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write( outside.path().join( "secret.txt" ) , "s" ).unwrap();
    #[cfg( unix )]
    {
        std::os::unix::fs::symlink( outside.path().join( "secret.txt" ) , dir.path().join( "leak.txt" ) )
            .unwrap();
        assert!( assets.serve( "/leak.txt" , &plain() ).is_none() );
    }
    let _ = ( dir , assets );
}

#[test]
fn the_root_answers_index_html() {
    let ( _dir , assets ) = site();
    let reply = assets.serve( "/" , &plain() ).unwrap();
    assert_eq!( reply.header( "Content-Type" ) , Some( "text/html; charset=utf-8" ) );
    assert!( String::from_utf8_lossy( &reply.body ).contains( "data-path" ) );
}

#[test]
fn a_declared_screen_gets_index_html_and_any_other_path_is_a_404() {
    let ( _dir , assets ) = site();
    assert!( assets.serve( "/admin/users" , &plain() ).is_some() );
    assert!( assets.serve( "/account/" , &plain() ).is_some() );
    assert!( assets.serve( "/signed-out/ended" , &plain() ).is_some() );
    assert!( assets.serve( "/signed-out/other" , &plain() ).is_none() );
    assert!( assets.serve( "/nowhere" , &plain() ).is_none() );
    assert!( assets.serve( "/Bad_Path" , &plain() ).is_none() );
    assert!( assets.serve( "/admin" , &plain() ).is_none() );
}

#[test]
fn a_missing_script_is_plain_not_found() {
    let reply = not_found_text();
    assert_eq!( ( reply.status , &reply.body[ .. ] ) , ( 404 , &b"Not found"[ .. ] ) );
}

#[test]
fn robots_txt_disallows_everything_even_without_a_file() {
    let ( _dir , assets ) = site();
    let reply = assets.serve( "/robots.txt" , &plain() ).unwrap();
    assert_eq!( &reply.body[ .. ] , b"User-agent: *\nDisallow: /\n" );
}

#[test]
fn credential_and_docs_pages_are_never_stored() {
    let ( _dir , assets ) = site();
    let login = assets.page( Page::Credential , &gzip_ok() ).unwrap();
    assert_eq!( login.header( "Cache-Control" ) , Some( "no-store, private" ) );
    assert_eq!( login.header( "Referrer-Policy" ) , Some( "no-referrer" ) );
    assert_eq!( login.header( "ETag" ) , None );
    assert_eq!( login.header( "X-Robots-Tag" ) , None );
    let docs = assets.page( Page::Docs , &plain() ).unwrap();
    assert_eq!( docs.header( "X-Robots-Tag" ) , Some( "noindex" ) );
    assert_eq!( docs.header( "Referrer-Policy" ) , Some( "no-referrer" ) );
    assert_eq!( &docs.body[ .. ] , b"<h1>docs</h1>" );
}

#[test]
fn the_static_directory_must_not_hand_out_a_secret() {
    let project = tempfile::tempdir().unwrap();
    let config = project.path().join( "config" );
    let app = project.path().join( "app" );
    let web = project.path().join( "web" );
    for dir in [ &config , &app , &web , &config.join( "web" ) ] {
        std::fs::create_dir_all( dir ).unwrap();
    }
    let secret = config.join( "secret.key" );
    std::fs::write( &secret , "k" ).unwrap();
    let protected: Vec<&Path> = vec![ &config , &app , &secret ];
    assert!( check_static_dir( &web , &protected ).is_ok() );
    assert!( check_static_dir( &project.path().join( "missing" ) , &protected ).is_ok() );
    for refused in [ &config , &app , &config.join( "web" ) , project.path() ] {
        let err = check_static_dir( refused , &protected ).unwrap_err();
        assert!( err.contains( "server.static_dir" ) , "{err}" );
    }
}

#[test]
fn the_shipped_frontend_serves_its_own_screens() {
    let assets = Assets::embedded();
    let index = assets.serve( "/" , &gzip_ok() ).unwrap();
    assert_eq!( index.status , 200 );
    assert!(
        assets.is_screen( "account" ) || assets.is_screen( "admin/users" ) || assets.is_screen( "users" )
    );
    assert!( assets.page( Page::Docs , &plain() ).is_some() );
    assert!( assets.serve( "/css/style.css" , &plain() ).is_some() );
    assert!( assets.serve( "/robots.txt" , &plain() ).is_some() );
}

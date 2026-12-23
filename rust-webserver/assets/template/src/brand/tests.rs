use super::*;

fn settings( name: &str ) -> BrandSettings {
    BrandSettings { name: name.into() , ..BrandSettings::default() }
}

fn plain() -> Conditions<'static> {
    Conditions::default()
}

#[test]
fn initials_are_the_first_letters_of_the_first_two_words() {
    assert_eq!( initials( "Todo board" ) , "TB" );
    assert_eq!( initials( "TodoBoard" ) , "TB" );
    assert_eq!( initials( "inventory" ) , "I" );
    assert_eq!( initials( "one two three" ) , "OT" );
    assert_eq!( initials( "  --  " ) , "A" );
    assert_eq!( initials( "" ) , "A" );
}

#[test]
fn an_accent_is_written_without_it_and_other_scripts_are_skipped() {
    assert_eq!( initials( "Écoute ça" ) , "EC" );
    assert_eq!( initials( "日本 app" ) , "A" );
}

#[test]
fn the_same_name_always_gets_the_same_palette_color() {
    let first = palette_accent( "Todo Board" , STYLE1 );
    assert_eq!( first , palette_accent( "  todo board " , STYLE1 ) );
    assert!( PALETTE_STYLE1.contains( &first ) );
    assert!( PALETTE_STYLE2.contains( &palette_accent( "Todo Board" , STYLE2 ) ) );
}

#[test]
fn the_palette_pick_is_fnv_1a_32_modulo_ten() {
    // FNV-1a 32 of "a" is 0xe40c292c = 3826002220; modulo ten is 0.
    assert_eq!( palette_accent( "a" , STYLE1 ) , PALETTE_STYLE1[ 0 ] );
    assert_eq!( palette_accent( "A" , STYLE2 ) , PALETTE_STYLE2[ 0 ] );
}

#[test]
fn settings_left_empty_are_worked_out_and_set_ones_win() {
    let worked = Brand::from( &settings( "Todo board" ) );
    assert_eq!( ( worked.initials.as_str() , worked.look.as_str() ) , ( "TB" , STYLE1 ) );
    assert!( PALETTE_STYLE1.contains( &worked.accent.as_str() ) );
    let set = Brand::from( &BrandSettings {
        name: " Notes ".into(),
        accent: "#AABBCC".into(),
        initials: "nx".into(),
        look: "style2".into(),
    } );
    assert_eq!( set.name , "Notes" );
    assert_eq!( set.accent , "#aabbcc" );
    assert_eq!( set.initials , "NX" );
    assert_eq!( set.look , STYLE2 );
    assert_eq!( Brand::from( &BrandSettings { look: "other".into() , ..settings( "x" ) } ).look , STYLE1 );
}

#[test]
fn every_palette_color_has_readable_ink() {
    for accent in PALETTE_STYLE1 {
        let brand = Brand::from( &BrandSettings {
            name: "x".into(),
            accent: accent.into(),
            ..Default::default()
        } );
        assert!( contrast( &brand.ink , accent ) >= 7.0 , "{accent}" );
    }
    for accent in PALETTE_STYLE2 {
        let brand = Brand::from( &BrandSettings {
            name: "x".into(),
            accent: accent.into(),
            look: STYLE2.into(),
            ..Default::default()
        } );
        assert!( contrast( &brand.ink , accent ) >= 4.5 , "{accent}" );
    }
}

#[test]
fn the_values_are_checked_as_the_spec_words_them() {
    assert!( valid_accent( "" ) && valid_accent( "#a1B2c3" ) );
    assert!( !valid_accent( "a1b2c3" ) && !valid_accent( "#abc" ) && !valid_accent( "#gggggg" ) );
    assert!(
        valid_initials( "" )
            && valid_initials( "AB1" )
            && !valid_initials( "ABCD" )
            && !valid_initials( "A-" )
            && !valid_initials( "é" )
    );
    assert!(
        valid_look( "" ) && valid_look( "style1" ) && valid_look( "style2" ) && !valid_look( "style3" )
    );
}

#[test]
fn every_brand_path_has_an_answer_that_is_always_fresh() {
    let icons = Icons::build( Brand::from( &settings( "Todo board" ) ) , None );
    for path in PATHS {
        let reply = icons.reply( path , &plain() ).unwrap_or_else( || panic!( "{path}" ) );
        assert_eq!( reply.status , 200 , "{path}" );
        assert_eq!( reply.header( "Cache-Control" ) , Some( "private, no-cache" ) , "{path}" );
        assert!( reply.header( "ETag" ).is_some() , "{path}" );
        assert!( !reply.body.is_empty() , "{path}" );
    }
    assert!( icons.reply( "/other.png" , &plain() ).is_none() );
}

#[test]
fn a_matching_tag_is_a_304() {
    let icons = Icons::build( Brand::from( &settings( "x" ) ) , None );
    let tag = icons.reply( "/icon.svg" , &plain() ).unwrap().header( "ETag" ).unwrap().to_string();
    let reply =
        icons.reply( "/icon.svg" , &Conditions { accept_encoding: "" , if_none_match: &tag } ).unwrap();
    assert_eq!( reply.status , 304 );
    assert!( reply.body.is_empty() );
}

#[test]
fn the_png_icons_have_the_sizes_the_manifest_names() {
    let icons = Icons::build( Brand::from( &settings( "Todo board" ) ) , None );
    for ( path , size ) in
        [ ( "/icon-192.png" , 192 ) , ( "/icon-512.png" , 512 ) , ( "/apple-touch-icon.png" , 180 ) ]
    {
        let ( width , height , _ ) = decode( &icons.reply( path , &plain() ).unwrap().body ).unwrap();
        assert_eq!( ( width , height ) , ( size , size ) , "{path}" );
    }
}

#[test]
fn the_monogram_has_the_accent_ground_and_ink_letters() {
    let brand = Brand::from( &BrandSettings {
        name: "x".into(),
        accent: "#ff0000".into(),
        initials: "I".into(),
        look: STYLE2.into(),
    } );
    let icons = Icons::build( brand.clone() , None );
    let ( width , _ , pixels ) =
        decode( &icons.reply( "/apple-touch-icon.png" , &plain() ).unwrap().body ).unwrap();
    let at = |x: usize , y: usize| &pixels[ ( y * width + x ) * 4..( y * width + x ) * 4 + 4 ];
    // The home-screen icon fills its corner; the center of an "I" is ink.
    assert_eq!( at( 1 , 1 ) , [ 255 , 0 , 0 , 255 ] );
    let ink = paint_of( &brand.ink );
    assert_eq!( &at( width / 2 , width / 2 )[ ..3 ] , &ink[ .. ] );
}

#[test]
fn the_rounded_icon_leaves_its_corners_clear() {
    let icons = Icons::build( Brand::from( &settings( "x" ) ) , None );
    let ( width , _ , pixels ) = decode( &icons.reply( "/icon-192.png" , &plain() ).unwrap().body ).unwrap();
    assert_eq!( pixels[ 3 ] , 0 );
    let middle = ( width / 2 * width + 4 ) * 4;
    assert_eq!( pixels[ middle + 3 ] , 255 );
}

#[test]
fn the_svg_has_the_monogram_as_two_paths() {
    let icons = Icons::build(
        Brand::from( &BrandSettings {
            name: "x".into(),
            accent: "#123456".into(),
            ..Default::default()
        } ),
        None,
    );
    let svg = String::from_utf8( icons.reply( "/icon.svg" , &plain() ).unwrap().body.to_vec() ).unwrap();
    assert!(
        svg.starts_with( "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1000 1000\">" )
    );
    assert_eq!( svg.matches( "<path" ).count() , 2 );
    assert!( svg.contains( "fill=\"#123456\"" ) );
}

#[test]
fn the_ico_holds_three_pngs() {
    let icons = Icons::build( Brand::from( &settings( "x" ) ) , None );
    let body = icons.reply( "/favicon.ico" , &plain() ).unwrap().body;
    assert_eq!( &body[ ..6 ] , [ 0 , 0 , 1 , 0 , 3 , 0 ] );
    assert_eq!( ( body[ 6 ] , body[ 22 ] , body[ 38 ] ) , ( 16 , 32 , 48 ) );
    let first_offset = u32::from_le_bytes( body[ 18..22 ].try_into().unwrap() ) as usize;
    assert_eq!( &body[ first_offset..first_offset + 4 ] , [ 0x89 , b'P' , b'N' , b'G' ] );
}

#[test]
fn the_manifest_names_the_app_the_accent_and_three_icons() {
    let icons = Icons::build(
        Brand::from( &BrandSettings {
            name: "Notes".into(),
            accent: "#123456".into(),
            ..Default::default()
        } ),
        None,
    );
    let manifest: serde_json::Value =
        serde_json::from_slice( &icons.reply( "/site.webmanifest" , &plain() ).unwrap().body ).unwrap();
    assert_eq!( manifest[ "name" ] , "Notes" );
    assert_eq!( manifest[ "short_name" ] , "Notes" );
    assert_eq!( manifest[ "start_url" ] , "/" );
    assert_eq!( manifest[ "display" ] , "standalone" );
    assert_eq!( manifest[ "theme_color" ] , "#123456" );
    assert_eq!( manifest[ "background_color" ] , "#ffffff" );
    assert_eq!( manifest[ "icons" ].as_array().unwrap().len() , 3 );
}

#[test]
fn brand_js_sets_the_look_and_cannot_be_closed_by_the_name() {
    let icons = Icons::build( Brand::from( &settings( "</script><b>&" ) ) , None );
    let script =
        String::from_utf8( icons.reply( "/js/brand.js" , &plain() ).unwrap().body.to_vec() ).unwrap();
    assert!( script.starts_with( "// " ) );
    assert_eq!( script.lines().count() , 3 );
    assert!(
        script.contains( "const Brand = {\"name\":\"\\u003c/script\\u003e\\u003cb\\u003e\\u0026\"" )
    );
    assert!( script.contains( "\"initials\":" ) );
    assert!(
        script.ends_with( "document.documentElement.setAttribute( \"data-look\" , Brand.look );\n" )
    );
    let order: Vec<_> = [ "name" , "initials" , "accent" , "look" , "ink" , "second" , "second_dark" ]
        .iter()
        .map( |key| script.find( &format!( "\"{key}\":" ) ).unwrap() )
        .collect();
    assert!( order.windows( 2 ).all( |pair| pair[ 0 ] < pair[ 1 ] ) );
}

fn square_png( size: u32 , rgba: [ u8; 4 ] ) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new( &mut out , size , size );
    encoder.set_color( png::ColorType::Rgba );
    encoder.set_depth( png::BitDepth::Eight );
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data( &rgba.repeat( ( size * size ) as usize ) ).unwrap();
    drop( writer );
    out
}

#[test]
fn an_own_icon_replaces_the_monogram_at_every_size() {
    let own = square_png( 600 , [ 10 , 200 , 30 , 255 ] );
    let icons = Icons::build( Brand::from( &settings( "x" ) ) , Some( &own ) );
    for ( path , size ) in
        [ ( "/icon-192.png" , 192 ) , ( "/icon-512.png" , 512 ) , ( "/apple-touch-icon.png" , 180 ) ]
    {
        let ( width , height , pixels ) = decode( &icons.reply( path , &plain() ).unwrap().body ).unwrap();
        assert_eq!( ( width , height ) , ( size , size ) , "{path}" );
        assert_eq!( &pixels[ ..4 ] , [ 10 , 200 , 30 , 255 ] , "{path}" );
    }
    let svg = String::from_utf8( icons.reply( "/icon.svg" , &plain() ).unwrap().body.to_vec() ).unwrap();
    assert!( svg.contains( "<image" ) && svg.contains( "data:image/png;base64," ) );
}

#[test]
fn a_file_that_is_not_a_png_is_ignored() {
    let icons = Icons::build( Brand::from( &settings( "x" ) ) , Some( b"GIF89a not a png" ) );
    let ( width , _ , pixels ) =
        decode( &icons.reply( "/apple-touch-icon.png" , &plain() ).unwrap().body ).unwrap();
    assert_eq!( width , 180 );
    assert_eq!( pixels[ 3 ] , 255 );
    assert!(
        String::from_utf8_lossy( &icons.reply( "/icon.svg" , &plain() ).unwrap().body )
            .contains( "<path" )
    );
}

#[test]
fn the_cache_keeps_files_until_a_setting_or_the_icon_changes() {
    let cache = BrandCache::default();
    let first = cache.icons( &settings( "one" ) , None );
    assert!( Arc::ptr_eq( &first , &cache.icons( &settings( "one" ) , None ) ) );
    assert!( !Arc::ptr_eq( &first , &cache.icons( &settings( "two" ) , None ) ) );
    let own = square_png( 64 , [ 1 , 2 , 3 , 255 ] );
    let with_icon = cache.icons( &settings( "two" ) , Some( &own ) );
    assert!( Arc::ptr_eq( &with_icon , &cache.icons( &settings( "two" ) , Some( &own ) ) ) );
    assert!( !Arc::ptr_eq( &with_icon , &cache.icons( &settings( "two" ) , None ) ) );
}

#[test]
fn every_letter_and_digit_has_an_outline() {
    for character in ( 'A'..='Z' ).chain( '0'..='9' ) {
        assert!( glyphs().contains_key( &character ) , "{character}" );
        let shape = letters( &character.to_string() );
        let ( min , max ) = bounds( &shape ).unwrap();
        assert!( min.0 > 100.0 && max.0 < 900.0 && min.1 > 100.0 && max.1 < 900.0 , "{character}" );
    }
}

package encryption

import (
	base64 "encoding/base64"
	json "encoding/json"
	os "os"
	testing "testing"
)

// cryptoCases is testdata/crypto_cases.json, the values every template must
// agree on (spec 07-crypto.md). The same file is in the Python and Rust
// templates.
type cryptoCases struct {
	Subkeys []struct { Key , Purpose , Subkey string }
	Fingerprints []struct { Key , Fingerprint string }
	Opens []sealedCase
	Refused []sealedCase
	TOTP []struct {
		Secret string
		Seconds uint64
		Code string
	}
}

type sealedCase struct { Name , Key , Bound , Sealed , Plain string }

func ( entry sealedCase ) open( t *testing.T ) ( result []byte , err error ) {
	t.Helper()
	sealed , err := base64.RawURLEncoding.DecodeString( entry.Sealed )
	if err != nil { t.Fatal( entry.Name , err ) }
	var bound []byte
	if entry.Bound != "" { bound = []byte( entry.Bound ) }
	result , err = ChaChaDecryptBound( entry.Key , sealed , bound )
	return
}

func TestTheSharedCasesAgree( t *testing.T ) {
	raw , err := os.ReadFile( "testdata/crypto_cases.json" )
	if err != nil { t.Fatal( err ) }
	var cases cryptoCases
	if err = json.Unmarshal( raw , &cases ); err != nil { t.Fatal( err ) }
	if len( cases.Subkeys ) == 0 || len( cases.Fingerprints ) == 0 || len( cases.Opens ) == 0 || len( cases.Refused ) == 0 || len( cases.TOTP ) == 0 { t.Fatal( "a list of cases is empty" ) }
	for _ , entry := range cases.Subkeys {
		if got := SubKey( entry.Key , entry.Purpose ); got != entry.Subkey { t.Errorf( "subkey %q of %q: %q" , entry.Purpose , entry.Key , got ) }
	}
	for _ , entry := range cases.Fingerprints {
		if got := KeyFingerprint( entry.Key ); got != entry.Fingerprint { t.Errorf( "fingerprint: %q" , got ) }
	}
	for _ , entry := range cases.Opens {
		if got , err := entry.open( t ); err != nil || string( got ) != entry.Plain { t.Errorf( "%s: %q %v" , entry.Name , got , err ) }
	}
	for _ , entry := range cases.Refused {
		if got , err := entry.open( t ); err == nil { t.Errorf( "%s opened: %q" , entry.Name , got ) }
	}
	for _ , entry := range cases.TOTP {
		if got , err := TOTPCode( entry.Secret , entry.Seconds / 30 ); err != nil || got != entry.Code { t.Errorf( "totp at %d: %q %v" , entry.Seconds , got , err ) }
	}
}

// whole-file feature:two_factor
package models

import (
	json "encoding/json"
	os "os"
	testing "testing"

	encryption "{{MODULE_PATH}}/server/encryption"
)

// However a recovery code is typed, what is stored for it is the hash every
// template agrees on (spec 07-crypto.md).
func TestTheSharedRecoveryCodesAgree( t *testing.T ) {
	raw , err := os.ReadFile( "../encryption/testdata/crypto_cases.json" )
	if err != nil { t.Fatal( err ) }
	var cases struct {
		RecoveryCodes []struct { Typed , SHA256 string } `json:"recovery_codes"`
	}
	if err = json.Unmarshal( raw , &cases ); err != nil || len( cases.RecoveryCodes ) == 0 { t.Fatal( "no cases" , err ) }
	for _ , entry := range cases.RecoveryCodes {
		if got := encryption.Sha256Hex( normalizeRecoveryCode( entry.Typed ) ); got != entry.SHA256 { t.Errorf( "%q: %s" , entry.Typed , got ) }
	}
}

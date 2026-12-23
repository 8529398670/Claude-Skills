"""crypto_cases.json: the values every template must agree on (spec
07-crypto.md). The same file is in the Go and Rust templates."""
from __future__ import annotations

import base64
import json
import unittest
from pathlib import Path

from app.core import encryption
from app.models import two_factor  # feature:two_factor

CASES = json.loads( Path( __file__ ).with_name( "crypto_cases.json" ).read_text( encoding="utf-8" ) )


def open_case( case: dict[ str , str ] ) -> bytes:
    sealed = base64.urlsafe_b64decode( case[ "sealed" ] + "=" * ( -len( case[ "sealed" ] ) % 4 ) )
    return encryption.xchacha_decrypt_bound( case[ "key" ] , sealed , case[ "bound" ].encode() or None )


class CryptoCasesTest( unittest.TestCase ):
    def each( self , name: str ):
        self.assertTrue( CASES[ name ] , name )
        for case in CASES[ name ]:
            with self.subTest( name , case=case ):
                yield case

    def test_subkeys( self ) -> None:
        for case in self.each( "subkeys" ):
            self.assertEqual( encryption.subkey( case[ "key" ] , case[ "purpose" ] ) , case[ "subkey" ] )

    def test_fingerprints( self ) -> None:
        for case in self.each( "fingerprints" ):
            self.assertEqual( encryption.key_fingerprint( case[ "key" ] ) , case[ "fingerprint" ] )

    def test_what_opens( self ) -> None:
        for case in self.each( "opens" ):
            self.assertEqual( open_case( case ) , case[ "plain" ].encode() )

    def test_what_is_refused( self ) -> None:
        for case in self.each( "refused" ):
            with self.assertRaises( encryption.CipherTextError ):
                open_case( case )

    # >>> feature:two_factor
    def test_totp( self ) -> None:
        for case in self.each( "totp" ):
            self.assertEqual( encryption.totp_code( case[ "secret" ] , case[ "seconds" ] // 30 ) , case[ "code" ] )

    def test_recovery_codes( self ) -> None:
        for case in self.each( "recovery_codes" ):
            self.assertEqual( encryption.sha256_hex( two_factor._normalize_recovery_code( case[ "typed" ] ) ) , case[ "sha256" ] )
    # <<< feature:two_factor


if __name__ == "__main__":
    unittest.main()

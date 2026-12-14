# Test certificates

`author.p12`, `distributor.p12` and `c.pem` are **throwaway test material**, made for the tests of this repository.

- One self-signed certificate (`CN=noxen-test`) and its key; both PKCS#12 files hold the same pair.
- The password, `testpass` (`password.txt`), is public on purpose.
- Samsung did not sign it, so no TV accepts a package signed with it.
- It protects nothing. Never use it for anything but tests.

Real certificates never belong in the repository. Noxen keeps the personal one outside it, in
`<data dir>/certificate/` with the password in the macOS Keychain. `.gitignore` excludes `*.p12`, `*.pfx`, `*.pwd`,
`*.key` and `password.txt`; the only exceptions are the files in this folder. A test (`tests/package.rs`) checks both
the fixtures and those rules.

## Regenerate

From the repository root, with OpenSSL:

```sh
dir=crates/wgt/tests/fixtures
key="$(mktemp)"
openssl req -x509 -newkey rsa:2048 -sha256 -days 36500 -nodes -subj "/CN=noxen-test" -keyout "$key" -out "$dir/c.pem"
for name in author distributor; do
  openssl pkcs12 -export -inkey "$key" -in "$dir/c.pem" -passout pass:testpass -out "$dir/$name.p12"
done
printf 'testpass\n' > "$dir/password.txt"
rm "$key"
cargo test -p noxen-wgt -p noxen-tizen
```

The private key exists only inside the two `.p12` files; `c.pem` is the certificate alone.

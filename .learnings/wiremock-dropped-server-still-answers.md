# A dropped `MockServer` still answers

Established: 2026-12-20 (#211), writing the test that the console command service cannot be reached.

`wiremock` keeps its servers in a pool. Dropping a `MockServer` returns it to the pool, where it keeps listening and answers 404 to any request, so a client pointed at its address gets a refusal, not a connection error. The test first failed for that reason: `Refused` came back where `Unreachable` was expected.

For an address that nothing listens on, bind `std::net::TcpListener` to `127.0.0.1:0`, take its port, and drop the listener; then use `http://127.0.0.1:<port>`. Another program could take the port in between, which is unlikely in a test run.

## Hello! This is the repository of Bitpart's External Memory Service.

With Bitpart, users can create bots to distribute VPNs or eSIMs to their subscribers. The EMS stores these codes for those bots.

You'll need a Postgres database. 

After cloning the repo, use the following commands to build and run the service:
``` cargo build ```

``` cargo run -- -vvv -b [port] -d [postgres db url]```

To run tests, run ```cargo test```. Currently, the database url is hardcoded into ```utils.rs```, so be sure to update it.

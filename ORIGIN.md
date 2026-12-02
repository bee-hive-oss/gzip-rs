# Origin of `tests/gnu_gzip_testsuite`

The files in `tests/gnu_gzip_testsuite/` are the official GNU gzip 1.15 tests/ directory
from GNU gzip 1.15, copied from the official tarball and not
modified.

- Upstream package: GNU gzip
- Version: 1.15
- Released: 20 September 2026
- Official download directory: <https://ftp.gnu.org/gnu/gzip/>
- Tarball: <https://ftp.gnu.org/gnu/gzip/gzip-1.15.tar.xz>
- SHA-256: `9aa0cc780dec156b8282844833b342ab7cb08c25d2cd9a1869cdd0df31deff48`
- License of the imported tests: GNU GPL version 3, same as the upstream
  package (see the upstream COPYING in the tarball).

The SHA-256 was computed from the official tarball downloaded from
ftp.gnu.org. `tests/run_gnu_testsuite.sh` runs this suite against this
project's `gzip` binary. It does not modify the imported files.

34 TESTS in tests/Makefile.am. gnulib-tests/ is not imported.

#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
php -l public/index.php >/dev/null
php -S 127.0.0.1:18080 public/index.php >/dev/null 2>&1 &
server=$!
trap 'kill $server' EXIT
sleep 1
curl -fsS -o /dev/null -D - http://127.0.0.1:18080/ | grep -qi "content-security-policy: default-src 'none'"
curl -fsS http://127.0.0.1:18080/api/health | grep -q '"ok"'
test "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:18080/..%2Fpublic%2Findex.php)" = 404
test "$(curl -s -o /dev/null -w '%{http_code}' -H 'Content-Type: application/json' -d '{"name":"A","email":"a@example.com","message":"m"}' http://127.0.0.1:18080/api/contact)" = 202
test "$(curl -s -o /dev/null -w '%{http_code}' -H 'Content-Type: application/json' -d '{"name":"A","email":"x","message":"m"}' http://127.0.0.1:18080/api/contact)" = 422
echo ok

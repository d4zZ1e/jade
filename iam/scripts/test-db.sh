#!/bin/sh
set -eu
case "${1:-start}" in
  start)
    docker run --detach --name iam-phase01-test-db --label iam.phase01=test \
      --env POSTGRES_PASSWORD=iam_test_only --env POSTGRES_USER=iam_test \
      --env POSTGRES_DB=iam_test --publish 127.0.0.1:55439:5432 postgres:17-alpine
    ;;
  ready) docker exec iam-phase01-test-db pg_isready -U iam_test -d iam_test ;;
  stop)
    test "$(docker inspect --format '{{ index .Config.Labels "iam.phase01" }}' iam-phase01-test-db)" = test
    docker rm --force --volumes iam-phase01-test-db
    ;;
  *) echo 'usage: sh scripts/test-db.sh start|ready|stop' >&2; exit 2 ;;
esac

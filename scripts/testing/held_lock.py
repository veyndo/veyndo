"""A second database session that keeps its transaction open, so that a suite can see who waits for whom and what others read meanwhile."""
import subprocess
import uuid

from testing.database import psql, target


def _where(database):
    """The connection of the suite, or the same server with another database."""
    container, user, own = target()
    return container, user, database or own


def _ask(statement, database=None):
    result = subprocess.run(psql(*_where(database), '-XqtA', '-v', 'ON_ERROR_STOP=1', '-c', statement), text=True, capture_output=True)
    return result.returncode, result.stdout.strip() or result.stderr


class Held:
    """A database session that keeps its transaction, and every lock in it, until it is released or committed, in the database of
    the suite or in another one of its server."""

    def __init__(self, statement, database=None):
        self.database = database
        self.name = f'held-{uuid.uuid4().hex[:8]}'
        self.session = subprocess.Popen(psql(*_where(database), '-XqAt', '-v', 'ON_ERROR_STOP=1'), text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.run(f"SET application_name='{self.name}';BEGIN;{statement}")

    def run(self, statement):
        """One more statement of the transaction. A statement that fails ends the session."""
        self.session.stdin.write(f"{statement};\nSELECT 'held';\n")
        self.session.stdin.flush()
        while line := self.session.stdout.readline():
            if line.strip() == 'held':
                return
        self.session.wait(timeout=10)
        raise AssertionError(('the session ended', statement))

    def waits(self):
        """Whether another session waits for this one."""
        status, count = _ask(f"SELECT count(*) FROM pg_stat_activity w WHERE EXISTS (SELECT 1 FROM pg_stat_activity h WHERE h.application_name='{self.name}' "
                             "AND h.pid = ANY(pg_blocking_pids(w.pid)))", self.database)
        assert status == 0, count
        return count != '0'

    def release(self):
        self._end('ROLLBACK')

    def commit(self):
        self._end('COMMIT')
        assert self.session.returncode == 0, 'the transaction was not committed'

    def _end(self, how):
        self.session.stdin.write(how + ';\n')
        self.session.stdin.close()
        self.session.wait(timeout=10)


def is_free(statement):
    """Whether nobody holds the rows of a `SELECT ... FOR UPDATE`."""
    status, answer = _ask(statement + ' NOWAIT')
    assert status == 0 or 'could not obtain lock' in answer, answer
    return status == 0

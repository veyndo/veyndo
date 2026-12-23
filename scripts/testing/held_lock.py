"""A second database session that keeps row locks, so that a suite can see who waits for whom."""
import subprocess
import uuid

from testing.database import psql, target


def _ask(statement):
    result = subprocess.run(psql(*target(), '-XqtA', '-v', 'ON_ERROR_STOP=1', '-c', statement), text=True, capture_output=True)
    return result.returncode, result.stdout.strip() or result.stderr


class Held:
    """A database session that keeps a lock until it is released."""

    def __init__(self, statement):
        self.name = f'held-{uuid.uuid4().hex[:8]}'
        self.session = subprocess.Popen(psql(*target(), '-XqAt', '-v', 'ON_ERROR_STOP=1'), text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.session.stdin.write(f"SET application_name='{self.name}';BEGIN;{statement};\nSELECT 'held';\n")
        self.session.stdin.flush()
        while self.session.stdout.readline().strip() != 'held':
            assert self.session.poll() is None, statement

    def waits(self):
        """Whether another session waits for this one."""
        status, count = _ask(f"SELECT count(*) FROM pg_stat_activity w WHERE EXISTS (SELECT 1 FROM pg_stat_activity h WHERE h.application_name='{self.name}' "
                             "AND h.pid = ANY(pg_blocking_pids(w.pid)))")
        assert status == 0, count
        return count != '0'

    def release(self):
        self.session.stdin.write('ROLLBACK;\n')
        self.session.stdin.close()
        self.session.wait(timeout=10)


def is_free(statement):
    """Whether nobody holds the rows of a `SELECT ... FOR UPDATE`."""
    status, answer = _ask(statement + ' NOWAIT')
    assert status == 0 or 'could not obtain lock' in answer, answer
    return status == 0

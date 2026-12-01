"""Reservation expiry through the real payment worker: an expired provider attempt is cancelled once (state `expired`) and puts its stock back exactly once; a second expiry pass finds nothing to release."""
import time


def run(g):
    call, sql, purchase, wait = g['call'], g['sql'], g['purchase'], g['wait']

    def stock():
        return dict(line.split('|') for line in sql("SELECT id,stock FROM products WHERE tenant='workshop' AND id IN ('notebook','mug') ORDER BY id").splitlines())

    before = stock()
    o, h = purchase()
    attempt = o['payment']['attemptId']
    wait(attempt, h, 'ready')
    taken = stock()
    assert all(int(taken[k]) == int(before[k]) - 1 for k in before), (before, taken)
    sql(f"UPDATE payment_attempts SET expires_at=now()-interval '1 second' WHERE id='{attempt}'")
    wait(attempt, h, 'expired')
    assert stock() == before, (before, stock())
    released = sql(f"SELECT count(*) FILTER (WHERE released_at IS NOT NULL),count(*) FROM order_inventory_reservations WHERE tenant='workshop' AND order_id='{o['id']}'")
    assert released == '2|2', released
    assert sql(f"SELECT count(*) FROM inventory_reservations WHERE tenant='workshop' AND attempt_id='{attempt}' AND NOT released") == '0'
    # Expire it again: the cancelled attempt is not picked up, nothing is put back twice.
    sql(f"UPDATE payment_attempts SET expires_at=now()-interval '1 second' WHERE id='{attempt}'")
    time.sleep(1.5)
    assert stock() == before, (before, stock())
    assert sql(f"SELECT count(*) FROM payment_jobs WHERE attempt_id='{attempt}' AND operation='cancel'") == '1'
    print('PASS expired provider attempt is cancelled once by the worker and returns its stock exactly once', flush=True)

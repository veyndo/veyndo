-- One native owner, one channel and pre-filtered consented cart IDs resolved from the consent owner; expired observations never contribute.
SELECT e.* FROM session_signal_events e
WHERE e.tenant=$1 AND e.channel_id=$2 AND e.purpose='analytics'
 AND e.created_at>=now()-make_interval(days=>$3) AND e.expires_at>now()
 AND e.cart_id=ANY($4)

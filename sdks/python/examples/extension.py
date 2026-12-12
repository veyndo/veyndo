"""Review a format 4 source on stdin. No installation or ticket export."""
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from veyndo_sdk import Auth, VeyndoClient  # noqa: E402

scope = os.environ["VEYNDO_SANDBOX"]
client = VeyndoClient(os.environ["VEYNDO_URL"], tenant=scope,
                      auth=Auth.personal_session(os.environ["VEYNDO_SESSION"]))
report = client.mcp.call("merchant.operations.package", {"source": json.load(sys.stdin)})
if report["format"] != 4 or report["target"]["scope"] != scope:
    raise ValueError("Unexpected package or shop")
print(json.dumps({key: report[key] for key in ("gaps", "lock", "ready", "reviewDigest")}))

"""Fixed test-fixture attachment; no product or guest command interface."""

import json
import socket


SENTINEL = {"execute": "device_add", "arguments": {
    "driver": "scsi-hd", "bus": "scsi0.0", "drive": "disk1",
    "id": "sentinel", "channel": 0, "scsi-id": 1, "lun": 0,
    "serial": "KIRIOS_SENTINEL"}, "id": "sentinel"}


def attach_sentinel():
    """Attach only the already-opened disposable sentinel backend after boot."""
    with socket.socket(socket.AF_UNIX) as connection:
        connection.settimeout(20)
        connection.connect("qmp")
        with connection.makefile("rwb") as stream:
            def receive():
                line = stream.readline(65537)
                if not line or len(line) > 65536:
                    raise RuntimeError("Invalid QMP fixture response")
                return json.loads(line)
            if "QMP" not in receive():
                raise RuntimeError("Missing QMP greeting")
            for request in [{"execute": "qmp_capabilities", "id": "capabilities"}, SENTINEL]:
                stream.write(json.dumps(request).encode() + b"\n")
                stream.flush()
                for _ in range(64):
                    response = receive()
                    if response.get("id") == request["id"]:
                        if "return" not in response or "error" in response:
                            raise RuntimeError("QMP fixture attachment refused")
                        break
                else:
                    raise RuntimeError("Missing QMP fixture reply")
    return SENTINEL

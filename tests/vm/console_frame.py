"""Strict stdout frame decoding for the disposable VM serial harness."""
import base64
import binascii
import re


def decode_frame(serial):
    frames = re.findall(rb"^KIRIOS_BINARY=([A-Za-z0-9+/=]*)\r*\n", serial, flags=re.M)
    if len(frames) != 1:
        raise RuntimeError("Missing or ambiguous binary console frame")
    try:
        return base64.b64decode(frames[0], validate=True)
    except (ValueError, binascii.Error) as error:
        raise RuntimeError("Malformed binary console frame") from error

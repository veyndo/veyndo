"""HTTPS in front of an installation of a suite, as a public host has it: browsers get sessions there over HTTPS only. The certificate is made for the run and signed by nobody."""
import asyncio
import pathlib
import ssl
import subprocess
import threading

from .installation import Installation


class HttpsFront:
    """Listens on a free loopback port and passes every byte on to `address`, which may be named later."""

    def __init__(self, folder):
        certificate, key = pathlib.Path(folder) / 'front.pem', pathlib.Path(folder) / 'front.key'
        if not certificate.exists():
            subprocess.run(['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', str(key), '-out', str(certificate), '-days', '1',
                            '-subj', '/CN=127.0.0.1', '-addext', 'subjectAltName=IP:127.0.0.1'], check=True, capture_output=True)
        self.address, self.loop = None, asyncio.new_event_loop()
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(certificate, key)
        threading.Thread(target=self.loop.run_forever, daemon=True).start()
        listening = asyncio.run_coroutine_threadsafe(asyncio.start_server(self.relay, '127.0.0.1', 0, ssl=context), self.loop).result(10)
        self.origin = f'https://127.0.0.1:{listening.sockets[0].getsockname()[1]}'

    async def relay(self, browser_in, browser_out):
        host, port = self.address
        server_in, server_out = await asyncio.open_connection(host, port)
        await asyncio.gather(self.pump(browser_in, server_out), self.pump(server_in, browser_out))

    @staticmethod
    async def pump(source, sink):
        try:
            while part := await source.read(65536):
                sink.write(part)
                await sink.drain()
        except (ConnectionError, ssl.SSLError):
            pass
        finally:
            sink.close()

    def close(self):
        self.loop.call_soon_threadsafe(self.loop.stop)


def public(name, key, folder, **settings):
    """An installation behind HTTPS; a browser gets a session at its public address only."""
    front = HttpsFront(folder)
    host = Installation(name, key, COMMERCE_PUBLIC_ORIGIN=front.origin, **settings)
    address = host.env['BIND_ADDR'].split(':')
    front.address, host.front = (address[0], int(address[1])), front
    return host

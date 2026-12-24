"""An S3-compatible object storage in a container of its own for a suite, with one bucket whose `public/` part everybody may read."""
import os
import subprocess
import time
import uuid

# Official MinIO images are no longer published; the archived Bitnami build bundles the `mc` client.
IMAGE = os.environ.get('TEST_MINIO_IMAGE', 'bitnamilegacy/minio:2025.5.24')


def docker(*args, check=True, given=None):
    result = subprocess.run(['docker', *args], input=given, text=True, capture_output=True)
    if check:
        assert result.returncode == 0, (args[:3], result.stderr)
    return result.stdout.strip()


class ObjectStore:
    def __init__(self):
        mark = uuid.uuid4().hex[:10]
        self.container = 'veyndo-media-minio-' + mark
        self.access, self.secret = 'media' + mark, uuid.uuid4().hex
        try:
            docker('run', '-d', '--name', self.container, '-p', '127.0.0.1::9000', '-e', 'MINIO_ROOT_USER=' + self.access,
                   '-e', 'MINIO_ROOT_PASSWORD=' + self.secret, IMAGE)
            self.url = 'http://127.0.0.1:' + docker('port', self.container, '9000/tcp').splitlines()[0].rsplit(':', 1)[1]
            for attempt in range(120):
                ready = subprocess.run(['docker', 'exec', self.container, 'mc', 'alias', 'set', 'local', 'http://127.0.0.1:9000', self.access, self.secret],
                                       capture_output=True, text=True)
                if ready.returncode == 0:
                    break
                time.sleep(.5)
            assert ready.returncode == 0, ready.stderr
            self.mc('mb', '--ignore-existing', 'local/media')
            # Only the content-addressed public prefix is anonymously readable (the CDN origin); private/ needs a signature.
            self.mc('anonymous', 'set', 'download', 'local/media/public')
        except BaseException:
            self.close()
            raise

    def mc(self, *args, given=None):
        return docker('exec', *(['-i'] if given else []), self.container, 'mc', *args, given=given)

    def settings(self):
        """What a server needs to keep its media here."""
        return {'MEDIA_STORAGE': 'object', 'MEDIA_OBJECT_ENDPOINT': self.url, 'MEDIA_OBJECT_BUCKET': 'media', 'MEDIA_OBJECT_ACCESS_KEY_ID': self.access,
                'MEDIA_OBJECT_SECRET_ACCESS_KEY': self.secret, 'MEDIA_PUBLIC_BASE_URL': self.url + '/media'}

    def put(self, key, text):
        self.mc('pipe', 'local/media/' + key, given=text)

    def keys(self):
        """Every object of the bucket."""
        return sorted(line.removeprefix('local/media/') for line in self.mc('find', 'local/media').splitlines())

    def stop(self):
        docker('stop', self.container)

    def close(self):
        docker('rm', '-f', self.container, check=False)

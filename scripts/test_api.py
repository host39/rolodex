"""Exercise the built server against a new disposable PostgreSQL container."""

import concurrent.futures
import json
import os
import secrets
import socket
import subprocess
import time
import uuid
from contextlib import closing, contextmanager
from http.client import HTTPConnection

BINARY = "target/debug/server"
TOKEN = secrets.token_hex(32)
HOST = "127.0.0.1"


def output(*command):
    return subprocess.check_output(command, text=True).strip()


@contextmanager
def database():
    password = secrets.token_hex(24)
    container = output("docker", "run", "--rm", "-d", "-p", "127.0.0.1::5432",
                       "-e", f"POSTGRES_PASSWORD={password}", "postgres:17-alpine")
    try:
        port = output("docker", "port", container, "5432/tcp").split(":")[-1]
        for _ in range(60):
            if not subprocess.call(["docker", "exec", container, "pg_isready", "-h", HOST, "-U", "postgres"],
                                   stdout=subprocess.DEVNULL):
                break
            time.sleep(0.5)
        else:
            raise RuntimeError("PostgreSQL did not start")
        yield container, f"postgres://postgres:{password}@{HOST}:{port}/postgres"
    finally:
        output("docker", "stop", container)


@contextmanager
def server(environment):
    process = subprocess.Popen([BINARY], env=environment)
    try:
        for _ in range(100):
            if process.poll() is not None:
                raise RuntimeError("Startup failed")
            if not subprocess.call([BINARY, "probe"], env=environment, stderr=subprocess.DEVNULL):
                break
            time.sleep(0.1)
        else:
            raise RuntimeError("Readiness timed out")
        yield
    finally:
        process.terminate()
        assert process.wait(timeout=10) == 0


def exercise(port):
    def request(status, path="", body=None, match=None, token=TOKEN, method=None):
        headers = {"Authorization": f"Bearer {token}"} if token else {}
        if match is not None:
            headers["If-Match"] = match
        with closing(HTTPConnection(HOST, port, timeout=10)) as connection:
            connection.request(method or ("GET" if body is None else "PUT"), "/v1/records" + path, body, headers)
            reply = connection.getresponse()
            assert reply.status in status, reply.status
            return reply.status, reply.getheader("ETag"), reply.read()

    path = "/" + str(uuid.uuid4())
    data = secrets.token_bytes(64)
    request([401], token=None)
    request([401], path, data, '"0"', token="x" * 64)
    request([404], path)
    request([400], "?after=bad")
    request([428], path, data)
    request([400], path, data, "*")
    request([400], path, b"short", '"0"')
    request([412], path, data, '"1"')
    assert request([204], path, data, '"0"')[1] == '"1"'
    request([412], path, data, '"0"')
    assert request([200], path) == (200, '"1"', data)
    choices = [secrets.token_bytes(32) for _ in range(2)]
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        results = list(pool.map(lambda item: request([204, 412], path, item, '"1"')[0], choices))
    assert sorted(results) == [204, 412]
    assert request([200], path) == (200, '"2"', choices[results.index(204)])
    request([428], path, method="DELETE")
    request([412], path, match='"1"', method="DELETE")
    request([401], path, match='"2"', token=None, method="DELETE")
    request([204], path, match='"2"', method="DELETE")
    request([404], path)
    request([412], path, match='"2"', method="DELETE")
    request([204], path, data, '"0"')
    ids = [path[1:]]
    for _ in range(100):
        ids.append(str(uuid.uuid4()))
        request([204], "/" + ids[-1], data, '"0"')
    entries = [{"id": identifier, "revision": 1} for identifier in sorted(ids)]
    assert json.loads(request([200])[2])["records"] == entries[:100]
    assert json.loads(request([200], "?after=" + entries[99]["id"])[2])["records"] == entries[100:]


def main():
    with socket.socket() as listener:
        listener.bind((HOST, 0))
        port = listener.getsockname()[1]
    with database() as (container, url):
        env = dict(os.environ, DATABASE_URL=url, ROLODEX_TOKEN=TOKEN, BIND=f"{HOST}:{port}", AUTO_MIGRATE="false")

        def refused(**changes):
            result = subprocess.run([BINARY], env=env | changes, capture_output=True, timeout=10)
            assert result.returncode and TOKEN.encode() not in result.stderr

        refused()
        refused(ROLODEX_TOKEN="weak", AUTO_MIGRATE="true")
        subprocess.run([BINARY, "migrate"], env=env, check=True)
        with server(env):
            exercise(port)
        with server(env | {"AUTO_MIGRATE": "true"}):
            pass
        output("docker", "exec", container, "psql", "-U", "postgres", "-c",
               "UPDATE _sqlx_migrations SET checksum='invalid'")
        refused()
        refused(AUTO_MIGRATE="true")


if __name__ == "__main__":
    main()

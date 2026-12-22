import argparse
import json
import sys

from .client import Client, initialize
from .model import MAX_JSON, RolodexError, parse_object, require


def read_input():
    body = sys.stdin.buffer.read(MAX_JSON + 1)
    require(len(body) <= MAX_JSON, "Input exceeds the record size limit")
    return parse_object(body)


def summary(record):
    return {"id": record.id, "revision": record.revision, "name": record.data["name"]}


def execute(arguments):
    client = Client.configured()
    match arguments.command:
        case "create":
            return summary(client.create(read_input()))
        case "update":
            return summary(
                client.update(arguments.id, arguments.revision, read_input())
            )
        case "search":
            results = client.search(arguments.query, archived=arguments.archived)
            return sorted(
                map(summary, results), key=lambda item: item["name"].casefold()
            )
        case "archive" | "restore":
            return summary(
                client.update(
                    arguments.id,
                    arguments.revision,
                    {"archived": arguments.command == "archive"},
                )
            )
        case "delete":
            client.delete(arguments.id, arguments.revision)
            return {"id": arguments.id, "deleted": True}
        case "show":
            record = client.get(arguments.id)
            return {"id": record.id, "revision": record.revision, "data": record.data}
        case "links":
            return client.links(arguments.id)


def main(argv=None):
    parser = argparse.ArgumentParser(prog="rolodex")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("init", help="Generate a new private key")
    commands.add_parser("create", help="Read a new contact as JSON on stdin")
    search = commands.add_parser(
        "search", help="List active contacts or search their details"
    )
    search.add_argument("query", nargs="?", default="")
    search.add_argument("--archived", action="store_true")
    for command in ("show", "links", "update", "archive", "restore", "delete"):
        operation = commands.add_parser(command)
        operation.add_argument("id")
        if command in ("update", "archive", "restore", "delete"):
            operation.add_argument("revision", type=int)
    arguments = parser.parse_args(argv)
    try:
        if arguments.command == "init":
            initialize()
        else:
            print(json.dumps(execute(arguments)))
        return 0
    except RolodexError as error:
        print(error, file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())

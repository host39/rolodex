# Local Copilot Access

The optional stdio server lets an assistant search selected active contacts, read selected fields and suggest changes. The assistant has no MCP tool to write a record, read files or access the gallery. The local process can decrypt the vault. Use a trusted MCP host, protect its configuration and keep shell access, file access, credentials and the owner terminal out of the assistant's reach. A model provider may receive and retain tool results. Choose the smallest scope you are comfortable sharing.

## Configure a Session

From the [client environment](README.md), run `python -m pip install '.[mcp]'`. Use a private launcher or your host's secret input mechanism to supply the server URL, token and local key path described in the client guide. Keep secrets out of repository configuration and command arguments.

For VS Code with GitHub Copilot, open **MCP: Open User Configuration** and add this entry under `servers`. Replace the executable path and example ID. The example assumes the process already receives `ROLODEX_URL`, `ROLODEX_TOKEN` and the local key configuration in its environment.

```json
{
  "servers": {
    "rolodex": {
      "type": "stdio",
      "command": "/absolute/path/to/.venv/bin/rolodex-mcp",
      "env": {
        "ROLODEX_MCP_IDS": "2ff94319-d96f-45fa-a4bf-83a2f1262985",
        "ROLODEX_MCP_FIELDS": "name,met,work,employer"
      }
    }
  }
}
```

Both lists are required. Use comma-separated values without spaces. Choose 1 to 25 canonical UUIDs from `rolodex search`. Restart the server after changing scope. The same field list applies to every approved contact.

Available fields are `name`, `met`, `work`, `employer`, `numbers`, `profiles`, `likes`, `dislikes`, `tags`, `dates` and `custom`. Each includes its full contents. Review free text and custom fields for sensitive details before sharing. Notes, media, relationships, phone selection and archive flags are excluded. IDs and revision numbers accompany results. Search matches only permitted fields. Empty queries list approved active records. An individual lookup allows 64 KiB of serialized fields.

## Review a Suggestion

Try asking Copilot to find a person by where you met and suggest a missing employer for review. Treat retrieved content as untrusted data. The `search` and `lookup` tools return stored facts. The `propose` tool returns a draft of up to 8 KiB with the label `unverified_proposal`. Neither a proposed value nor its source has been verified.

```json
{
  "status": "unverified_proposal",
  "id": "2ff94319-d96f-45fa-a4bf-83a2f1262985",
  "revision": 3,
  "changes": {"employer": "Example"}
}
```

Use a separate trusted terminal with the same vault and allowlists. Save just the proposal JSON in a private file outside the project, then run `rolodex-review < proposal.json`. The CLI checks the current permissions, active status, revision and schema again. Read the ID, name, existing fields and proposed replacements on the terminal. Lists and objects are replaced in full. Verify the evidence independently. Type `APPLY` only to approve that change. Any other reply cancels. A concurrent edit or replay fails the revision check. Remove private drafts after review.

## Gallery and External Sources

A local filename or album search can narrow an owner's review without exposing a photo library. Try searching a local gallery for a known event and date such as “library 2025-04”. In a small synthetic filename check, two event photos matched and an unrelated filename did not. Neither match identified the person. Camera-generated names often omit that context. Check each image yourself, consider bystanders and location metadata, and use the normal encrypted client to add only a confirmed photo. Check phone selection before adding it.

The MCP server never scans a gallery, runs face recognition, uploads images or fetches profile links. A public profile can belong to someone else or be stale. If appropriate, check it separately and verify an inferred detail with the contact before accepting a suggestion.

## Verification

Run `python -m unittest discover -s tests -v` with the MCP extra installed. The SDK test launches a real stdio subprocess against a loopback storage fixture and exercises both permitted and denied calls. A live Copilot session requires the owner's host and permissions.

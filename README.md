## Tables for Windows

Tables is a minimal, native spreadsheet app. It's like Apple Notes for Excel.

> **This is an unofficial fork of [taylorotwell/tables](https://github.com/taylorotwell/tables), Taylor Otwell's Mac app, ported to Windows 10 and 11.** Its purpose is 100% 1:1 parity with the Mac app: the same features, the same look and the same version numbers. Nothing new is added, and the only changes are where a Windows equivalent is needed. All credit for Tables goes to Taylor.

- Over 100 of the functions you already know, from `SUM` and `IF` to `XLOOKUP`.
- Currency, percent and date formats, text styles, and cell colors.
- Sorting, filling, and undo.
- CSV import and export.
- Tables kept on your PC, or in OneDrive, Dropbox, iCloud Drive or any other folder you choose.
- A built-in MCP server, so you can modify tables from Claude or ChatGPT.

Tables is written in Rust with [Rune](https://github.com/anomalyco/rune).

<p align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="assets/windows/screenshot-dark.png">
<img src="assets/windows/screenshot-light.png" width="750" alt="Tables on Windows, showing a monthly budget">
</picture>
</p>

## Installing Tables

Tables needs 64-bit Windows 10 or 11. Download either of these:

- [Tables-Setup.exe](https://github.com/aneeskhan47/tables-windows/releases/latest/download/Tables-Setup.exe) installs Tables and adds it to the Start menu.
- [Tables-Portable.zip](https://github.com/aneeskhan47/tables-windows/releases/latest/download/Tables-Portable.zip) runs without installing. Unzip it first.

Neither is signed, so Windows may warn you the first time. Choose **More info**, then **Run anyway**.

On a Mac, get [the original](https://github.com/taylorotwell/tables).

## What's Different on Windows

Each of these is the Windows equivalent of something in the Mac app:

| On a Mac | On Windows |
| --- | --- |
| Command shortcuts, such as Command-Z | Ctrl shortcuts, such as Ctrl+Z |
| A menu bar | The toolbar, right-click menus and the same shortcuts, such as Ctrl+O to import and Ctrl+Shift+E to export |
| Window buttons at the left | Window buttons at the right, where the toolbar makes room for them |
| On My Mac | On My PC |
| Show Folder opens Finder | Show Folder opens File Explorer |
| Opens CSV files from Finder | Opens CSV files from File Explorer: right-click one, then **Open with** > **Tables**. The installer adds this |
| Finds synced folders where macOS keeps them | Finds OneDrive, Dropbox, iCloud Drive and Google Drive where Windows keeps them |
| Connects the Claude and ChatGPT apps for Mac | Connects the Claude and ChatGPT apps for Windows |
| Agents reach the app through a Unix socket | Agents reach the app through a named pipe |
| Tables are kept in `~/Library/Application Support` | Tables are kept in `.tables` in your user folder |
| A signed app in a zip file | An unsigned installer and portable zip file |
| Updates itself | Not available: download new versions from the [releases page](https://github.com/aneeskhan47/tables-windows/releases) |

## Connecting Your Agents

Tables speaks [MCP](https://modelcontextprotocol.io), so an agent can read, create and edit your tables while you watch. Ctrl+Z takes back an agent's edits one step at a time, and agents can't delete a table.

To add an installed Tables to Claude Code, in PowerShell:

```powershell
claude mcp add --scope user tables -- "$env:LOCALAPPDATA\Programs\Tables\tables.exe" mcp
```

To add it to Codex:

```powershell
codex mcp add tables -- "$env:LOCALAPPDATA\Programs\Tables\tables.exe" mcp
```

Then ask for something like "Make a table comparing these three quotes". Tables opens by itself if it is closed.

## Building Tables

With [Rust](https://rustup.rs) and PowerShell 7, this puts the installer and zip file in `dist`:

```powershell
pwsh scripts/windows-app.ps1
```

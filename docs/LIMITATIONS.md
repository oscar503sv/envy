# Known limitations of Envy 0.1.0

**English** · [Español](LIMITATIONS.es.md)

## Editing

- Masking only applies to variable values: values inside comments and unparsed lines stay visible.
- Envy refuses to open files larger than 8 MiB or with more than 200,000 lines.
- Undo keeps the last 1,000 changes of each file. Very large values can make that history use a lot of memory.
- Envy only opens local files. Remote locations such as `sftp://` or `smb://` are rejected, so Envy never has to watch them for changes.

## Saving

- Detecting external changes is best-effort, not locking. Envy checks the file right before replacing it, but a program that writes in the instant between that check and the replacement can have its change overwritten.
- Envy saves by writing a new file and renaming it over the old one, so the file gets a new inode. Owner, group and permissions are kept. Other extended attributes are not copied; if a save would change the file's ACL or SELinux label, Envy reports an error instead of claiming success.
- Envy will not save in place when that cannot be done safely: symbolic links, files with hard links, files owned by another user or group, and files in folders that other users can write to (unless the folder has the sticky bit, like `/tmp`). Save is blocked and Save As is offered instead.
- When a file is replaced externally by renaming (as Vim does), opening that path again opens a new window instead of focusing the window that shows the conflict.
- The notice for a file opened through a symbolic link does not say which link was used, and opening a second link to the same file replaces the notice without any visible change.

## Workspace

- The Workspace only lists the files directly inside a project folder and its service folders; it never browses subfolders.
- If a registered folder is on an unresponsive mount (for example a disconnected network or FUSE share), its listing gives up after a few seconds and shows a notice with "Try Again"; the other folders keep working. Envy scans at most four folders at a time, so with four unresponsive mounts the remaining folders wait until those time out.
- The comparison with `.env.example` refreshes when you return to the Envy window, not while it stays focused.

## Flatpak

- The sandbox only sees the folders and files you choose. Opening a single file does not give access to the files next to it, so comparing with `.env.example` needs the folder added as a project.
- Changes made outside the sandbox are detected by checking the file when the window regains focus and periodically while it is open, not instantly.
- If a project folder is deleted and created again, or its access is revoked, Envy cannot tell the two cases apart: both show the same message, and "Choose Folder…" recovers the project. Removing a project from Envy does not revoke the sandbox's access to it; you can do that in GNOME Settings › Apps.
- The SELinux label of a file cannot be checked inside the sandbox. A file in a shared folder with its own label (for example `container_file_t`) may get the folder's default label after a save from the Flatpak.
- A symbolic link opened as a single file reaches Envy already resolved by the document portal, so Envy edits the target and shows no link notice.

## Other

- The interface is translated into Spanish only. Translations into other languages are welcome.

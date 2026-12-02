# Feather Cloud Workspaces

Feather uses the existing Firebase project `feather-translation-work` for sign-in and Firestore storage.

- Personal snapshots are stored under `personalWorkspaces/{Firebase UID}/snapshot/current`.
- Team snapshots are stored under `teams/{team ID}/snapshot/current` and require a matching team membership record.
- Snapshot text is split into revisioned chunks; the manifest changes only after every chunk is written. Older chunks are removed after the new manifest is committed.
- The first time Personal Cloud is selected, Feather copies the active local workspace into the cloud workspace if no remote snapshot exists. Local Workspace edits never sync automatically.
- Team owners create teams in the Teams page and grant access by adding a member's Firebase UID. A team member must have a Feather account first.

Firestore was enabled and `firestore.rules` was deployed to the Firebase project during setup. To deploy future rule changes, run:

```powershell
firebase deploy --only firestore:rules --project feather-translation-work
```

The default Firebase project is recorded in `.firebaserc`.

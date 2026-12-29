# Log lines written by the worker and the app. Keys start with log-.
log-adb-not-found = ADB not found! Install platform-tools and add it to PATH (or put a platform-tools folder next to the exe).
log-protected-skipped = Protected package skipped: { $pkg }
log-profile-loaded = Profile loaded: { $name } ({ $matched } packages selected{ $blocked ->
    [0] { "" }
   *[other] , { $blocked } protected skipped
})
log-invalid-ip = Invalid IP address: { $ip }
log-connecting = Connecting to device: { $target }
log-adb-connect-attempt = adb connect (attempt { $attempt }): { $message }
log-connected = Connected!
log-unauthorized = Device unauthorized: accept the debugging prompt on the TV.
log-connect-failed = Connection failed! Check the IP and Network Debugging.
log-adb-state = ADB: { $message } [{ $state }]
log-scanning = Scanning installed packages...
log-package-list-failed = Could not fetch the package list.
log-packages-found = { $count ->
    [one] { $count } package found ({ $user } user apps).
   *[other] { $count } packages found ({ $user } user apps).
}
log-dry-run = DRY-RUN: no changes will be made on the device.
log-freezing = Freezing selected packages...
log-cleaning = Cleaning bloatware packages...
log-cancelled = Cancelled.
log-pkg-protected = -> { $pkg }  [PROTECTED] skipped
log-pkg-dry-freeze = -> { $pkg }  [DRY-RUN] not frozen
log-pkg-dry-remove = -> { $pkg }  [DRY-RUN] not removed
log-pkg-frozen = -> { $pkg }  [FROZEN]
log-pkg-done = -> { $pkg }  [DONE]
log-pkg-enabled = -> { $pkg }  [ENABLED]
log-pkg-failed = -> { $pkg }  [FAIL] { $error }
log-pkg-play-store = -> { $pkg }  [PLAY STORE] It was installed later, reinstall it from the Play Store
log-summary-removed = Summary: { $ok } removed, { $fail } failed, { $skipped } skipped.
log-summary-frozen = Summary: { $ok } frozen, { $fail } failed, { $skipped } skipped.
log-summary-restored = Summary: { $ok } restored, { $fail } failed, { $manual } need reinstalling from the Play Store.
log-backup-saved = Backup saved: { $path }
log-backup-failed = Backup failed: { $error }
log-animations = Speeding up animations ({ $scale }x)...
log-dexopt-running = Running dexopt, this may take 10-30 min. Do not power off the device.
log-dexopt-timeout = Dexopt timed out; it may still be running on the device, so no reboot.
log-dexopt-done = Dexopt finished ({ $time }).
log-rebooting = Rebooting device...
log-completed = PROCESS COMPLETED!
log-restore-using = Using backup: { $path }
log-restore-read-failed = Could not read backup: { $error }
log-restore-other-device = Note: this backup belongs to another device ({ $serial })
log-restoring-animations = Restoring animation settings...
log-fetching-list = Fetching package list...
log-list-saved = Package list saved: { $path } ({ $count } packages)
log-write-failed = Could not write file: { $error }
log-trimming = Trimming caches...
log-trimmed = Caches trimmed!
log-error = Error: { $error }
log-key-error = Key error ({ $label }): { $error }
log-text-sent = Text sent.
log-text-error = Text error: { $error }
log-screenshot-taking = Taking screenshot...
log-screenshot-saved = Screenshot saved: { $path } ({ $kb } KB)
log-screenshot-invalid = Invalid PNG data returned.
log-screenshot-failed = Screenshot failed: { $error }

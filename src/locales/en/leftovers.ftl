# Leftover file scan and cleanup dialog. (en)

# Variables: $count (items), $size (text), $errors (count). Plurals use CLDR categories.
cleanup-done =
    Leftover cleanup finished: { $count ->
        [one] { $count } item cleaned
       *[other] { $count } items cleaned
    } ({ $size }), { $errors ->
        [one] { $errors } error
       *[other] { $errors } errors
    }.

ui-clean-selected = Clean Selected
ui-clean-up-leftover-files = Clean up leftover files?
ui-cleaned = CLEANED
ui-cleaning = Cleaning
ui-cleaning-leftovers = Cleaning leftovers
ui-created = Created
ui-deleted-files-are-not-backed-up-an = Deleted files are not backed up and cannot be recovered. Select items to remove:
ui-download-leftovers-sdcard-download = Download leftovers (/sdcard/Download)
ui-found = Found:
ui-leftover-cleanup-skipped = Leftover cleanup skipped.
ui-leftovers-found = Leftovers found
ui-no-leftover-files-found = No leftover files found.
ui-permission-denied-or-command-faile = permission denied or command failed
ui-removed-app-folders-android-data-o = Removed app folders (Android/data, obb, media)
ui-scanning-for-leftover-files-after = Scanning for leftover files after uninstall...
ui-scanning-leftovers = Scanning leftovers

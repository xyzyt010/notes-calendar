# sync-harness.ps1 - push the repo's capture harness to the VM and prove it landed.
#
# WHY THIS EXISTS
# The verification scripts run on the VM out of /tmp, but they are SOURCE in this
# repo (tools/).  Nothing kept the two in step, so a stale /tmp copy silently
# became the thing every verifier measured against.  That actually happened:
# verifier K ran a pre-v1.1.44 /tmp/hovertest2.sh whose sidebar-row coordinate
# (150,360) hovers the Trash row and whose "+" coordinate (1470,36) lands in the
# 1-px gap between the + and sign-out circles - so it reported two "faults" in
# the committed harness that do not exist.  Measured with the repo's own file
# pushed fresh: the Archive row scores 1.389/2.596 (the Trash row 1.736/4.664),
# and the "+" hover really does paint #aecbfa -> #bcdbff with the glyph going
# #0b326e -> #0c3677.
#
# The VM's /tmp is also wiped on reboot, which destroys every capture AND every
# web reference with it - so the references must be re-captured in the same
# session as each round anyway (the calendar's date rolls over at midnight).
#
# Run this before ANY verification loop.

$ErrorActionPreference = "Stop"
$key  = "$HOME\.ssh\hs01_windows_key"
$vmhost = "hs01@192.168.1.12"

# ---- VM-side scripts: everything the loop needs, and only that. -------------
$files = @(
    # comparers / analysis
    "tools/gcmp.py",
    "tools/vfy_focus.py",
    "tools/vfy_ascii.py",
    "tools/vfy_aasplit.py",
    "tools/vfy_ghostink.py",
    "tools/vfy_hoverchk.py",
    "tools/vfy_full.py",
    "tools/vfy_regions.py",
    "tools/vfy_structblur.py",
    "tools/vfy_popover.py",
    "tools/vfy_notecount.py",
    "tools/vfy_blobs.py",
    "tools/vfy_extra.py",
    # notes capture
    "tools/webhover.py",
    "tools/weblogincap.py",
    "tools/webcap_editor2.py",
    "tools/login3x.sh",
    "tools/states2.sh",
    "tools/hovertest2.sh",
    "tools/verG_loop.sh",
    "tools/hoverparity.sh",
    "tools/hoverround3.sh",
    "tools/views.sh",
    "tools/vfy_editorshot.sh",
    "tools/notes12states.sh",
    "tools/notes12cmp.py",
    "tools/verK_webcap.py",
    "tools/verK_compactcap.py",
    "tools/launch_clean.py",
    "tools/mkverifier.py",
    "tools/login_cfg.py",
    "tools/parity_seed_native.py",
    "tools/parity_fixture.py",
    # calendar capture
    "tools/vfyC_round.sh",
    "tools/vfyC_nativecap.sh",
    "tools/vfyC_webcap.py",
    "tools/vfyC_cmp.py",
    "tools/vfyC_blocks.py",
    "tools/vfyC_clean_db.py",
    "tools/vfyC_data.py"
)

# de-duplicate while keeping order (the file list is hand-maintained)
$seen = @{}
$files = $files | Where-Object { if ($seen.ContainsKey($_)) { $false } else { $seen[$_] = $true; $true } }

$pushed = 0
foreach ($f in $files) {
    if (-not (Test-Path $f)) { Write-Warning "missing $f - skipped"; continue }
    $name = Split-Path $f -Leaf
    scp -i $key $f "${vmhost}:/tmp/$name" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "scp failed for $f" }
    $pushed++
}

# prove the copies match, by hash, on both sides
Write-Host ""
Write-Host "harness pushed to /tmp on $vmhost - verifying by md5 ($pushed files)"
$bad = 0
foreach ($f in $files) {
    if (-not (Test-Path $f)) { continue }
    $name = Split-Path $f -Leaf
    $local = (Get-FileHash $f -Algorithm MD5).Hash.ToLower()
    $remote = (ssh -i $key $vmhost "md5sum /tmp/$name 2>/dev/null") -split " " | Select-Object -First 1
    $remote = "$remote".Trim().ToLower()
    if ($local -ne $remote) {
        $bad++
        Write-Host ("  DIFF {0,-24} local {1}  remote {2}" -f $name, $local, $remote)
    }
}
if ($bad -gt 0) { throw "$bad file(s) did not land - the VM copy is still stale" }
Write-Host "  all $pushed files match by md5"
Write-Host ""
Write-Host "SYNC-HARNESS-DONE"
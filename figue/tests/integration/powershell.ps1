# The Rust harness supplies the generated completers in a profile-free process.
if ($root -cne 'untouched') { throw 'Dot-sourcing leaked variables' }
$script:checks = 0
function Assert-Completion(
    [string]$line, [string[]]$expected, [string[]]$absent = @(), [int]$cursor = $line.Length
) {
    $result = TabExpansion2 -inputScript $line -cursorColumn $cursor
    $texts = @($result.CompletionMatches | ForEach-Object { $_.CompletionText })
    foreach ($item in $expected) {
        if ($texts -cnotcontains $item) {
            throw "Missing <$item> for <$line> at $cursor. Got <$($texts -join ', ')>"
        }
    }
    foreach ($item in $absent) {
        if ($texts -ccontains $item) { throw "Unexpected <$item> for <$line>" }
    }
    $script:checks++
}

Assert-Completion 'figue-probe ' @('repo', 'repositories', 'r', 'status', 'shape', '--format', '-f')
Assert-Completion 'figue-probe.exe re' @('repo', 'repositories') @('status')
Assert-Completion 'figue-alias r cr' 'create'
Assert-Completion 'chain r cr' 'create'
Assert-Completion "& './Program Files/figue-probe.exe' repo a" 'add'
Assert-Completion 'figue-probe inv --li' '--limit'
Assert-Completion 'figue-probe inventory --ve' '--verbose'
Assert-Completion 'figue-probe --se' @('--settings', '--settings.enabled', '--settings.rendering')
Assert-Completion "figue-probe --settings 'config file.json' repo c" 'create'
Assert-Completion 'figue-probe repo --settings.rendering j' 'json-lines'
Assert-Completion 'figue-probe --settings.rendering=pl' "'--settings.rendering=plain text'"
Assert-Completion 'figue-probe --rendering pl' "'plain text'"
Assert-Completion 'figue-probe --settings.enabled f' 'false'
Assert-Completion 'figue-probe --settings.enabled true st' 'status'
Assert-Completion 'figue-probe --settings.enabled repo c' 'create'
Assert-Completion 'figue-probe --no-settings.enabled st' 'status'
Assert-Completion 'figue-probe repo ' @('create', 'add', '--format', '--shape') @('repo', 'status', 'shape')
Assert-Completion 'figue-probe repositories add --fo' @('--force', '--format')
Assert-Completion 'figue-probe repo create --no-r' '--no-replace'
Assert-Completion 'figue-probe --completions p' @('powershell', 'pwsh')
Assert-Completion 'figue-probe --format ' @('text', 'json-lines', "'plain text'") @('repo', '--help')
Assert-Completion 'figue-probe --location sa' 'SavedGames' @('saved-games')
Assert-Completion 'figue-probe --fmt j' 'json-lines'
Assert-Completion 'figue-probe --fmt o' '''O''''Reilly $(throw 1)'''
Assert-Completion 'figue-probe --fmt="pl" status' "'--fmt=plain text'" @() 'figue-probe --fmt="pl'.Length
Assert-Completion 'figue-probe --fmt=J' '--fmt=json-lines'
Assert-Completion 'figue-probe --fmt="pl' "'--fmt=plain text'"
Assert-Completion "figue-probe --format 'js" 'json-lines'
Assert-Completion 'figue-probe -f j' 'json-lines'
Assert-Completion 'figue-probe -vvf t' 'text'
Assert-Completion 'figue-probe --color j' 'json-lines'
Assert-Completion 'figue-probe --color --fo' '--format'
Assert-Completion 'figue-probe --out repo st' 'status'
Assert-Completion "figue-probe -o 'repo create' re" 'repo'
Assert-Completion 'figue-probe --output $(throw "do not evaluate") re' 'repo'
Assert-Completion 'figue-probe --output ' @() @('status', 'repo', '--format')
Assert-Completion 'figue-probe --out=repo repo c' 'create'
Assert-Completion 'figue-probe repo create -f "name with spaces" j' 'json-lines'
Assert-Completion 'figue-probe repo create "name with spaces" --fmt text j' 'json-lines'
Assert-Completion 'figue-probe repo add name text json-lines t' 'text'
Assert-Completion 'figue-probe repo add -- -filename j' 'json-lines'
Assert-Completion 'figue-probe repo add -- --fo' @() @('--format', '--force')
Assert-Completion 'figue-probe --unknown repo c' 'create'
Assert-Completion 'figue-probe missing repo c' @() @('create')
Assert-Completion 'figue-probe re[xyz]' @() @('repo', 'repositories')
Assert-Completion 'figue-probe repo create --sh' '--shape'
Assert-Completion 'figue-probe --shape=2 repo a' 'add'
Assert-Completion 'figue-probe shape ' @('list', 'show') @('--format', '--shape')
Assert-Completion 'figue-probe shape show --d' '--depth'
Assert-Completion 'figue-probe shape help sh' 'show'
Assert-Completion 'figue-probe shape -- sh' @() @('show')
Assert-Completion 'figue-probe shape show it' @('a::Item', 'b::Item') @('Item')
Assert-Completion 'figue-probe shape show b::I' 'b::Item' @('a::Item')
Assert-Completion 'figue-probe shape show help it' @() @('a::Item', 'b::Item')
Assert-Completion "figue-probe shape show 'User''s x'" '''User''''s $record [1]''' @() "figue-probe shape show 'User''s ".Length
Assert-Completion 'figue-probe shape show -d 2 us' '''User''''s $record [1]'''
Assert-Completion 'figue-probe repo cx status' 'create' @('status') 'figue-probe repo c'.Length

# Windows PowerShell 5.1 does not dispatch native completers for these tokens.
if ($PSVersionTable.PSVersion.Major -ge 7) {
    Assert-Completion 'figue-probe -' @('-f', '-v', '-V', '--format')
    Assert-Completion 'figue-probe --' @('--format', '--fmt') @('-f')
    Assert-Completion 'figue-probe -v' '-v' @('-V')
    Assert-Completion 'figue-probe -V' '-V' @('-v')
    Assert-Completion 'figue-probe -f=j' '-f=json-lines'
    Assert-Completion 'figue-probe -vvfj' '-vvfjson-lines'
}
Write-Output "$($PSVersionTable.PSVersion) $script:checks completion checks passed"

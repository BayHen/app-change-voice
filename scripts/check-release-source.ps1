param([Parameter(Mandatory = $true)][string]$Tag)
$ErrorActionPreference = 'Stop'
if ($Tag -notmatch '^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$') { throw 'Use a stable semantic version tag vMAJOR.MINOR.PATCH' }
git fetch origin release --no-tags
if ($LASTEXITCODE -ne 0) { throw 'Cannot verify release branch' }
$head = git rev-parse HEAD
$release = git rev-parse origin/release
$tagCommit = git rev-parse "$Tag^{commit}"
if ($LASTEXITCODE -ne 0 -or $head -ne $release -or $head -ne $tagCommit) {
    throw 'Release must build the exact release branch tip and its matching tag; development branches are forbidden.'
}
$env:RELEASE_TAG = $Tag
node scripts/check-version.mjs
if ($LASTEXITCODE -ne 0) { throw 'Release version validation failed' }

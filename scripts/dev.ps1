$python = Get-Command python.exe -ErrorAction SilentlyContinue
if (-not $python) {
    Write-Error 'Python 3.13 or later must be installed and on PATH.'
    exit 1
}
& $python.Source (Join-Path $PSScriptRoot 'dev.py') @args
exit $LASTEXITCODE

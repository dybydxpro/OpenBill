param([string]$In, [string]$Out)
$quoted = [IO.File]::ReadAllLines($In) | Where-Object { $_ -ne '' } | ForEach-Object {
    $s = $_ -replace '"', '\"'
    if ($s.EndsWith('\')) { $s += '\' }
    '"' + $s + '"'
}
[IO.File]::WriteAllLines($Out, [string[]]$quoted)

[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)] [string]$Version,
  [string]$Notes = "Feather Studio release",
  [string]$ReleaseTag = "",
  [string]$BundleRoot = "R:\feather-target\release\bundle",
  [string]$OutputPath = "latest.json",
  [string]$Repository = "SaKhant/feather-studio-translation-work",
  [string]$PubDate = ""
)

$cleanVersion = $Version.Trim().TrimStart('v')
if ([string]::IsNullOrWhiteSpace($ReleaseTag)) { $ReleaseTag = "v$cleanVersion" }
if (-not (Test-Path -LiteralPath $BundleRoot)) { throw "Bundle directory not found: $BundleRoot" }

$platforms = [ordered]@{}
$signatureFiles = Get-ChildItem -LiteralPath $BundleRoot -Recurse -File -Filter '*.sig'
foreach ($signatureFile in $signatureFiles) {
  $assetPath = $signatureFile.FullName.Substring(0, $signatureFile.FullName.Length - 4)
  if (-not (Test-Path -LiteralPath $assetPath)) { continue }
  $asset = Get-Item -LiteralPath $assetPath
  if ($asset.Name -notmatch [regex]::Escape($cleanVersion)) { continue }

  $platform = if ($asset.Extension -ieq '.msi') {
    'windows-x86_64-msi'
  } elseif ($asset.Extension -ieq '.exe' -and $asset.Name -like '*setup.exe') {
    'windows-x86_64-nsis'
  } else {
    continue
  }

  $signature = (Get-Content -Raw -LiteralPath $signatureFile.FullName).Trim()
  if ([string]::IsNullOrWhiteSpace($signature)) { throw "Empty signature: $($signatureFile.FullName)" }
  $platforms[$platform] = [ordered]@{
    signature = $signature
    url = "https://github.com/$Repository/releases/download/$ReleaseTag/$($asset.Name)"
  }
}

if ($platforms.Count -eq 0) {
  throw "No matching signed NSIS/MSI assets found for version $cleanVersion under $BundleRoot"
}

$date = if ([string]::IsNullOrWhiteSpace($PubDate)) {
  (Get-Date).ToUniversalTime().ToString('o')
} else {
  $PubDate
}

$manifest = [ordered]@{
  version = $cleanVersion
  notes = $Notes
  pub_date = $date
  platforms = $platforms
}

$json = $manifest | ConvertTo-Json -Depth 6
$utf8NoBom = [System.Text.UTF8Encoding]::new($false)
[System.IO.File]::WriteAllText($OutputPath, $json, $utf8NoBom)
Write-Host "Wrote $OutputPath with $($platforms.Count) platform asset(s)."

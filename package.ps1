# Build the offline, current-user MSI with the Windows Installer automation API.
param([switch]$SkipBuild, [string]$ReleaseDir)
$ErrorActionPreference = 'Stop'
if (!$SkipBuild) { & "$PSScriptRoot\build.ps1" -Release }
$version = (Get-Content "$PSScriptRoot\src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version
$release = if ($ReleaseDir) { (Resolve-Path -LiteralPath $ReleaseDir).Path } else { "$PSScriptRoot\src-tauri\target\release" }
$out = "$PSScriptRoot\dist"
$stage = "$PSScriptRoot\src-tauri\target\msi"
$base = "PointCat-$version-x64"
$null = New-Item -ItemType Directory -Force -Path $out,$stage
# Keep the standalone guide and its local screenshots together in both packages.
Copy-Item -LiteralPath "$PSScriptRoot\USER_GUIDE.md" -Destination "$stage\README.md" -Force
$files = @("$release\pointcat.exe","$release\WebView2Loader.dll","$stage\README.md")
$screens = "$PSScriptRoot\screenshots"
Compress-Archive -LiteralPath ($files + @($screens)) -DestinationPath "$out\$base-portable.zip" -Force

$files += @('light','dark','balls','about','linux') | ForEach-Object { Join-Path $screens "$_.png" }

function Invoke-InstallerMethod($Object, $Method, $Arguments) {
    $Object.GetType().InvokeMember($Method, 'InvokeMethod', $null, $Object, $Arguments)
}
function Add-InstallerTable($Table, $Columns, $Formats, $Keys, $Rows) {
    $lines = @($Columns, $Formats, "$Table $Keys") | ForEach-Object { $_.Replace(' ', [char]9) }
    foreach ($row in $Rows) { $lines += $row.Replace('|', [char]9).Replace('~LONG~','|') }
    [IO.File]::WriteAllText("$stage\$Table.idt", ($lines -join [Environment]::NewLine) + [Environment]::NewLine, [Text.Encoding]::ASCII)
    try { Invoke-InstallerMethod $db 'Import' @($stage,"$Table.idt") }
    catch { throw "Failed to import $Table. $_" }
}
function New-InstallerSequence($table, $actions) {
    $rows = foreach ($action in $actions) {
        $number = $action.Split(' ')[0]
        $name = $action.Split(' ')[1]
        "$name||$number"
    }
    Add-InstallerTable $table 'Action Condition Sequence' 's72 S255 I2' 'Action' $rows
}

Push-Location $stage
try {
    $ddf = @('.OPTION EXPLICIT','.Set CabinetNameTemplate=PointCat.cab','.Set DiskDirectory1=.',
        '.Set CompressionType=MSZIP','.Set MaxDiskSize=0','.Set Cabinet=on','.Set Compress=on')
    $fileRows = @()
    for ($i=0; $i -lt $files.Length; $i++) {
        $f = Get-Item -LiteralPath $files[$i]
        $id = @('PointCatExe','Loader','Readme','Light','Dark','Balls','About','Linux')[$i]
        $name = @('PointCat.exe','WEBVIE~1.DLL~LONG~WebView2Loader.dll','README.md','light.png','dark.png','balls.png','about.png','linux.png')[$i]
        $ddf += '"' + $f.FullName + '" ' + $id
        $fileRows += "$id|$id|$name|$($f.Length)|||512|$($i+1)"
    }
    $ddf | Set-Content -Encoding ascii -LiteralPath payload.ddf
    makecab.exe /F payload.ddf | Out-Null
    if ($LASTEXITCODE) { throw 'Cabinet build failed' }
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $msi = "$stage\$base.msi"
    $db = Invoke-InstallerMethod $installer OpenDatabase @($msi,3)
    $summary = $db.GetType().InvokeMember('SummaryInformation','GetProperty',$null,$db,@(12))
    $properties = @{
        2='Installation Database'; 3='PointCat'; 4='PointCat'; 7='x64;1033'
        9=[guid]::NewGuid().ToString('B').ToUpperInvariant(); 14=500; 15=10; 18='PointCat'; 19=2
    }
    foreach ($entry in $properties.GetEnumerator()) {
        $summary.GetType().InvokeMember('Property','SetProperty',$null,$summary,@($entry.Key,$entry.Value))
    }
    Invoke-InstallerMethod $summary Persist $null

    Add-InstallerTable Property 'Property Value' 's72 l0' 'Property' @(
        'ProductCode|{CA101715-E719-46B2-B426-9CB32AAA53B5}',
        'UpgradeCode|{5C260E2D-0F9B-438D-9B03-19F762B27689}',
        'ProductName|PointCat','Manufacturer|PointCat',"ProductVersion|$version",
        'ProductLanguage|1033','INSTALLLEVEL|1','ARPNOMODIFY|1','SecureCustomProperties|POINTCAT_OLD'
    )
    Add-InstallerTable Upgrade 'UpgradeCode VersionMin VersionMax Language Attributes Remove ActionProperty' 's38 S20 S20 S255 i4 S255 s72' 'UpgradeCode VersionMin VersionMax Language Attributes' @(
        "{5C260E2D-0F9B-438D-9B03-19F762B27689}||$version||0||POINTCAT_OLD"
    )
    Add-InstallerTable Directory 'Directory Directory_Parent DefaultDir' 's72 S72 l255' 'Directory' @(
        'TARGETDIR||SourceDir','LocalAppDataFolder|TARGETDIR|.',
        'Programs|LocalAppDataFolder|Programs','INSTALLDIR|Programs|PointCat','ProgramMenuFolder|TARGETDIR|.','IMAGES|INSTALLDIR|SCREEN~1~LONG~screenshots'
    )
    Add-InstallerTable Feature 'Feature Feature_Parent Title Description Display Level Directory_ Attributes' 's38 S38 L64 L255 I2 i2 S72 i2' 'Feature' @(
        'App||PointCat|Animated cat pointer|1|1|INSTALLDIR|0'
    )
    Add-InstallerTable Component 'Component ComponentId Directory_ Attributes Condition KeyPath' 's72 S38 s72 i2 S255 S72' 'Component' @(
        'PointCatExe|{353A953F-DC42-4559-9D53-63D976873FA9}|INSTALLDIR|256||PointCatExe',
        'Loader|{0A77141B-7612-4678-9D2B-852706C4B612}|INSTALLDIR|256||Loader',
        'Readme|{82B32F50-D197-4937-9133-B78357EF5B72}|INSTALLDIR|256||Readme',
        'Light|{932A5577-650C-440B-9ACA-3EB407B2C954}|IMAGES|256||Light',
        'Dark|{722EB5B0-7B1A-4710-A916-6A924FA56D0E}|IMAGES|256||Dark',
        'Balls|{15A38247-B102-47E6-B839-1E312541A864}|IMAGES|256||Balls',
        'About|{688B4776-E479-47D8-9ECA-F28A59640AA8}|IMAGES|256||About',
        'Linux|{B158C3B4-2AF3-4E5B-B601-CB9381FC62F3}|IMAGES|256||Linux'
    )
    Add-InstallerTable FeatureComponents 'Feature_ Component_' 's38 s72' 'Feature_ Component_' @(
        'App|PointCatExe','App|Loader','App|Readme','App|Light','App|Dark','App|Balls','App|About','App|Linux'
    )
    Add-InstallerTable File 'File Component_ FileName FileSize Version Language Attributes Sequence' 's72 s72 l255 i4 S72 S20 I2 i2' 'File' $fileRows
    Add-InstallerTable Media 'DiskId LastSequence DiskPrompt Cabinet VolumeLabel Source' 'i2 i4 L64 S255 S32 S72' 'DiskId' @(
        "1|$($files.Length)||#PointCat.cab||"
    )
    Add-InstallerTable Shortcut 'Shortcut Directory_ Name Component_ Target Arguments Description Hotkey Icon_ IconIndex ShowCmd WkDir' 's72 s72 l128 s72 s72 S255 L255 I2 S72 I2 I2 S72' 'Shortcut' @(
        'PointCatStart|ProgramMenuFolder|PointCat|PointCatExe|[#PointCatExe]||PointCat animated pointer||||1|INSTALLDIR'
    )
    $cost = @('200 FindRelatedProducts','800 CostInitialize','900 FileCost','1000 CostFinalize')
    New-InstallerSequence InstallUISequence ($cost + @('1300 ExecuteAction'))
    New-InstallerSequence InstallExecuteSequence ($cost + @(
        '1400 InstallValidate','1500 InstallInitialize','1510 RemoveExistingProducts','1600 ProcessComponents',
        '1800 UnpublishFeatures','3200 RemoveShortcuts','3500 RemoveFiles',
        '4000 InstallFiles','4500 CreateShortcuts','6100 RegisterUser',
        '6200 RegisterProduct','6300 PublishFeatures','6400 PublishProduct','6600 InstallFinalize'
    ))
    New-InstallerSequence AdminUISequence @('800 CostInitialize','900 FileCost','1000 CostFinalize','1300 ExecuteAction')
    New-InstallerSequence AdminExecuteSequence @('800 CostInitialize','900 FileCost','1000 CostFinalize',
        '1400 InstallValidate','1500 InstallInitialize','3900 InstallAdminPackage','4000 InstallFiles','6600 InstallFinalize')

    $view = Invoke-InstallerMethod $db OpenView @('INSERT INTO _Streams (Name, Data) VALUES (?, ?)')
    $record = Invoke-InstallerMethod $installer CreateRecord @(2)
    $record.GetType().InvokeMember('StringData','SetProperty',$null,$record,@(1,'PointCat.cab'))
    Invoke-InstallerMethod $record SetStream @(2,"$stage\PointCat.cab")
    Invoke-InstallerMethod $view Execute @($record)
    Invoke-InstallerMethod $view Close $null
    Invoke-InstallerMethod $db Commit $null
    foreach ($obj in @($record,$view,$summary,$db,$installer)) {
        $null = [Runtime.InteropServices.Marshal]::FinalReleaseComObject($obj)
    }
    Copy-Item -LiteralPath $msi -Destination "$out\$base.msi" -Force
    Get-ChildItem -Path "$out\$base*" | Select-Object Name, Length
} finally { Pop-Location }

& "$PSScriptRoot\tools\package-setup.ps1" -PackageDirectory $out


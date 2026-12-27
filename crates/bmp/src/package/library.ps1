$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
$inventory=$env:BMP_ARCHIVES | ConvertFrom-Json
$window=New-Object Windows.Forms.Form
$window.Text='BMP 2.0  |  '+$inventory.labels[0]
$window.StartPosition='CenterScreen'
$window.ClientSize=New-Object Drawing.Size(626,455)
$window.FormBorderStyle='FixedDialog'
$window.MaximizeBox=$false
$window.Font=New-Object Drawing.Font('Segoe UI',10)
$window.BackColor=[Drawing.Color]::FromArgb(234,239,247)
function Add-Label($text,$x,$y,$width,$height) {
    $label=New-Object Windows.Forms.Label
    $label.SetBounds($x,$y,$width,$height)
    $label.Text=$text
    $window.Controls.Add($label)
    return $label
}
function Add-Action($text,$op,$x,$y,$w) {
    $button=New-Object Windows.Forms.Button
    $button.SetBounds($x,$y,$w,34)
    $button.Text=$text
    $button.Tag=$op
    $button.BackColor=[Drawing.Color]::White
    $button.Add_Click({$window.Tag=$this.Tag; $window.Close()})
    $window.Controls.Add($button)
    return $button
}
$title=Add-Label ($inventory.labels[1]) 20 12 580 30
$title.Font=New-Object Drawing.Font('Segoe UI',14,[Drawing.FontStyle]::Bold)
$title.ForeColor=[Drawing.Color]::FromArgb(20,46,93)
$status=if($inventory.active -eq 'off'){($inventory.labels[2])}else{$inventory.labels[3]+'   '+$inventory.active}
$scene=if($inventory.classicScenes){($inventory.labels[4])}else{'HD'}
$null=Add-Label ($status+'     |     '+$inventory.labels[5]+'   '+$scene) 21 47 590 24
$list=New-Object Windows.Forms.ListBox
$list.SetBounds(22,75,582,90)
$list.IntegralHeight=$false
$window.Controls.Add($list)
foreach($a in $inventory.archives){
    $description=if($a.valid){[string]$a.pictures+' '+$inventory.labels[6]+', '+$a.scenes+' '+$inventory.labels[7]}else{($inventory.labels[8])}
    if($a.legacy){$description+='   ('+$inventory.labels[9]+')'}
    $null=$list.Items.Add($a.name+'     |     '+$description)
}
$use=Add-Action ($inventory.labels[10]) 'use' 22 173 132
$check=Add-Action ($inventory.labels[11]) 'check' 162 173 106
$upgrade=Add-Action ($inventory.labels[12]) 'upgrade' 276 173 154
$null=Add-Action ($inventory.labels[13]) 'disable' 438 173 166
$null=Add-Label ($inventory.labels[14]) 22 218 550 22
$null=Add-Action ($inventory.labels[15]) 'art' 22 243 190
$null=Add-Action ($inventory.labels[16]) 'clubs' 220 243 182
$null=Add-Action ($inventory.labels[17]) 'both' 410 243 194
$null=Add-Label ($inventory.labels[5]) 22 296 108 25
$null=Add-Action 'HD' 'hd-scenes' 132 289 100
$null=Add-Action 'Classic' 'classic-scenes' 240 289 117
$null=Add-Action ($inventory.labels[18]) 'hd-check' 365 289 92
$null=Add-Action ($inventory.labels[19]) 'exit' 465 289 139
$null=Add-Label ($inventory.labels[20]) 22 343 575 54
$list.Add_SelectedIndexChanged({
    if($list.SelectedIndex -lt 0){return}
    $item=$inventory.archives[$list.SelectedIndex]
    $use.Enabled=$item.valid
    $upgrade.Enabled=$item.valid -and $item.legacy
})
if($list.Items.Count){
    $list.SelectedIndex=0
    for($i=0;$i -lt $list.Items.Count;$i++){
        if($inventory.archives[$i].name -eq $inventory.active){$list.SelectedIndex=$i}
    }
}else{
    $use.Enabled=$check.Enabled=$upgrade.Enabled=$false
    $null=$list.Items.Add(($inventory.labels[21]))
    $list.Enabled=$false
}
$null=Add-Action 'Deutsch' 'de' 22 404 190
$null=Add-Action 'English' 'en' 220 404 182
$null=Add-Action 'Italiano' 'it' 410 404 194
$null=$window.ShowDialog()
$selection=if($list.SelectedIndex -ge 0){$inventory.archives[$list.SelectedIndex].name}else{''}
[Console]::Write(([string]$window.Tag)+' '+$selection)

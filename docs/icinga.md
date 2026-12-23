# Icinga 2 integration

[icinga2/omniplugins.conf](../icinga2/omniplugins.conf) defines one CheckCommand per plugin:
`omni-file`, `omni-filecontent`, `omni-disk`, `omni-process`, `omni-cluster`,
`omni-service`, `omni-eventlog`, `omni-journal`, `omni-perfcounter`, `omni-window`.

1. Copy the binaries to the agents, e.g. `C:\Program Files\lostping\OmniPlugins` or
   `/usr/lib/lostping/omniplugins`.
2. Tell every agent where they are (`constants.conf`):

   ```icinga2
   const OmniPluginDir = "C:\\Program Files\\lostping\\OmniPlugins"   // Windows
   const OmniPluginDir = "/usr/lib/lostping/omniplugins"             // Linux
   ```

3. Put `omniplugins.conf` into a global zone, e.g. `zones.d/global-templates/`.

Variables: the shared options are `omni_warning`, `omni_critical`, `omni_timeout`,
`omni_skip_weekday`, `omni_only_between` and `omni_verbose`; every plugin option is
`omni_<plugin>_<option>`, e.g. `omni_file_path`, `omni_disk_free`, `omni_eventlog_level`.
Options that can be given several times take an array.

```icinga2
apply Service "spool-stuck-files" {
  check_command = "omni-file"
  command_endpoint = host.name
  vars.omni_file_path = "D:\\spool\\in"
  vars.omni_file_older_than = "30m"
  vars.omni_critical = "0"
  vars.omni_only_between = "06:00-22:00"
  assign where host.vars.role == "spooler"
}

apply Service "omni-disk" {
  check_command = "omni-disk"
  command_endpoint = host.name
  vars.omni_disk_exclude = [ "/boot", "/boot/efi" ]
  vars.omni_warning = "85%"
  vars.omni_critical = "95%"
  assign where host.vars.os == "Linux"
}

apply Service "nginx-errors" {
  check_command = "omni-journal"
  command_endpoint = host.name
  vars.omni_journal_unit = [ "nginx" ]
  vars.omni_journal_priority = "err"
  vars.omni_journal_list = true
  assign where "nginx" in host.vars.apps
}

apply Service "legacy-error-dialog" {
  check_command = "omni-window"
  command_endpoint = host.name
  vars.omni_window_process = "legacy.exe"
  vars.omni_window_class = "#32770"
  vars.omni_critical = "0"
  assign where "legacy" in host.vars.apps
}

object Service "web-cluster" {
  host_name = "icinga-master.example.com"
  check_command = "omni-cluster"
  vars.omni_cluster_api_url = "https://icinga-master.example.com:5665"
  vars.omni_cluster_ca = "/var/lib/icinga2/certs/ca.crt"
  vars.omni_cluster_api_user = "cluster-check"
  vars.omni_cluster_api_password = "change-me"   // passed as environment variable, not on the command line
  // or: vars.omni_cluster_api_password_file = "/etc/icinga2/cluster-check.pw"
  vars.omni_cluster_service = "apache2"
  vars.omni_cluster_hosts = [ "web1", "web2", "web3" ]
  vars.omni_warning = "3:"
  vars.omni_critical = "2:"
}
```

Windows paths in Icinga strings need doubled backslashes (`"D:\\spool"`), or use a raw
string: `{{{\Processor(_Total)\% Processor Time}}}`.

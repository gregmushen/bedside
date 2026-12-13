//! Answers captured read-only from real daemons (bedside 0.4.0dev,
//! 2026-12-12) for the TUI's tests: `t` (listening sockets) and `j`/`k`
//! (jobs and one job's series) from a Mac (macOS, the root helper) and
//! gpu-box (Linux, an NVIDIA GPU, the daemon not root). Series are the
//! `C` answers' bucket averages in their stored units: `start step nb
//! tier`, then `name scale v,v,-,...` (`-`: no data), series without data
//! left out. One job's label, agent and unit were renamed.

pub const MAC_PORTS: &str = r#"t=1797131828
complete=1
unreadable=0
source=helper

tcp	0.0.0.0	22	1	0	0	launchd	/sbin/launchd
tcp	::	22	1	0	0	launchd	/sbin/launchd
tcp	0.0.0.0	80	77485	1	501	Python	/opt/homebrew/Cellar/python@3.14/3.14.10/Frameworks/Python.framework/Versions/3.14/Resources/Python.app/Contents/MacOS/Python /Users/mac/src/homebase/hub.py --catalog /Users/mac/src/homebase/catalog.json serve
tcp	::	80	77485	1	501	Python	/opt/homebrew/Cellar/python@3.14/3.14.10/Frameworks/Python.framework/Versions/3.14/Resources/Python.app/Contents/MacOS/Python /Users/mac/src/homebase/hub.py --catalog /Users/mac/src/homebase/catalog.json serve
tcp	0.0.0.0	88	413	1	0	kdc	/System/Library/PrivateFrameworks/Heimdal.framework/Helpers/kdc
tcp	::	88	413	1	0	kdc	/System/Library/PrivateFrameworks/Heimdal.framework/Helpers/kdc
tcp	0.0.0.0	445	1	0	0	launchd	/sbin/launchd
tcp	::	445	1	0	0	launchd	/sbin/launchd
tcp	100.103.80.104	2708	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
tcp	fd7a:115c:a1e0::cf39:5068	2708	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
tcp	0.0.0.0	5000	77489	1	501	ControlCenter	/System/Library/CoreServices/ControlCenter.app/Contents/MacOS/ControlCenter
tcp	::	5000	77489	1	501	ControlCenter	/System/Library/CoreServices/ControlCenter.app/Contents/MacOS/ControlCenter
tcp	0.0.0.0	7000	77489	1	501	ControlCenter	/System/Library/CoreServices/ControlCenter.app/Contents/MacOS/ControlCenter
tcp	::	7000	77489	1	501	ControlCenter	/System/Library/CoreServices/ControlCenter.app/Contents/MacOS/ControlCenter
tcp	127.0.0.1	7265	21201	21190	501	node	Raycast Backend    
tcp	::	7443	74011	1	501	sheprd-remote-control	/Users/mac/Library/Caches/mbx/targets/v1/3f240a84334c34926de9366d3e5988b3117aadb35133fd2aa73de350920fecef/debug/Sheprd.app/Contents/MacOS/sheprd-remote-control serve --state-dir /Users/mac/.local/state/herdr/gpui/remote --port 7443 --bind all --privacy excerpt --device-idle-days 30 --relay https://sfo3.relay.sheprd.org --relay-pin CwavFJ088phCb422oqSczCoLrBYTe4rOm1L5pvaSmj4 --herdr-socket /Users/mac/.config/herdr/herdr-client.sock --chat-dir /Users/mac/.local/state/herdr/acp --core-socket /Users/mac/.local/
tcp	100.103.80.104	7777	62119	1	501	bedside	/Users/mac/.local/bin/bedside daemon
tcp	127.0.0.1	8021	1	0	0	launchd	/sbin/launchd
tcp	::1	8021	1	0	0	launchd	/sbin/launchd
tcp	100.103.80.104	8765	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
tcp	127.0.0.1	8765	92616	1	501	Python	/opt/homebrew/Cellar/python@3.15/3.15.2/Frameworks/Python.framework/Versions/3.15/Resources/Python.app/Contents/MacOS/Python -m http.server 8765 --bind 127.0.0.1 --directory site
tcp	fd7a:115c:a1e0::cf39:5068	8765	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
tcp	0.0.0.0	8790	77485	1	501	Python	/opt/homebrew/Cellar/python@3.14/3.14.10/Frameworks/Python.framework/Versions/3.14/Resources/Python.app/Contents/MacOS/Python /Users/mac/src/homebase/hub.py --catalog /Users/mac/src/homebase/catalog.json serve
tcp	::	8790	77485	1	501	Python	/opt/homebrew/Cellar/python@3.14/3.14.10/Frameworks/Python.framework/Versions/3.14/Resources/Python.app/Contents/MacOS/Python /Users/mac/src/homebase/hub.py --catalog /Users/mac/src/homebase/catalog.json serve
tcp	100.103.80.104	8841	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
tcp	fd7a:115c:a1e0::cf39:5068	8841	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
tcp	::	8852	77481	1	501	Python	/opt/homebrew/Cellar/python@3.12/3.12.16/Frameworks/Python.framework/Versions/3.12/Resources/Python.app/Contents/MacOS/Python /Users/mac/src/photo-age-dating/server.py --port 8852 --allow-host mahyar-pro-14 --allow-host mahyar-pro-14.taile584c3.ts.net --allow-host 100.103.80.104 --allow-host fd7a:115c:a1e0::cf39:5068
tcp	127.0.0.1	32222	71011	1	501	OrbStack Helper	/Applications/OrbStack.app/Contents/Frameworks/OrbStack Helper.app/Contents/MacOS/OrbStack Helper vmgr -build-id macho:f05617e057d83e1c951ceb158b6406f3 -handoff
tcp	::1	32222	71011	1	501	OrbStack Helper	/Applications/OrbStack.app/Contents/Frameworks/OrbStack Helper.app/Contents/MacOS/OrbStack Helper vmgr -build-id macho:f05617e057d83e1c951ceb158b6406f3 -handoff
tcp	0.0.0.0	45193	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
tcp	::	45875	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
tcp	127.0.0.1	47911	7279	1	501	bedside	/private/tmp/claude-501/s/573035761257/scratchpad/proto4/v030-target/release/bedside daemon --interval 1 --config /private/tmp/claude-501/s/573035761257/scratchpad/proto4/man/d2/config.toml --data /private/tmp/claude-501/s/573035761257/scratchpad/proto4/man/d2/data --socket /private/tmp/claude-501/s/573035761257/scratchpad/proto4/man/d2/sock
tcp	127.0.0.1	49050	37447	1	0	ArqAgent	/Applications/Arq.app/Contents/Resources/ArqAgent.app/Contents/MacOS/ArqAgent
tcp	::1	49050	37447	1	0	ArqAgent	/Applications/Arq.app/Contents/Resources/ArqAgent.app/Contents/MacOS/ArqAgent
tcp	127.0.0.1	49051	37447	1	0	ArqAgent	/Applications/Arq.app/Contents/Resources/ArqAgent.app/Contents/MacOS/ArqAgent
tcp	127.0.0.1	50762	61154	1	501	Brave Browser	/Applications/Brave Browser.app/Contents/MacOS/Brave Browser
tcp	::	51073	77530	1	501	rapportd	/usr/libexec/rapportd
tcp	::	51074	77530	1	501	rapportd	/usr/libexec/rapportd
tcp	127.0.0.1	52887	78021	96775	501	2.1.346	claude --dangerously-skip-permissions --resume 8b21df35-adab-4c51-94d6-5c47dd678e10
tcp	127.0.0.1	57588	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
tcp	127.0.0.1	58879	46924	46432	501	2.1.346	claude --dangerously-skip-permissions
tcp	0.0.0.0	60430	77530	1	501	rapportd	/usr/libexec/rapportd
tcp	::	60430	77530	1	501	rapportd	/usr/libexec/rapportd
tcp	127.0.0.1	60478	94452	63514	501	2.1.346	claude --dangerously-skip-permissions
tcp	127.0.0.1	64305	71011	1	501	OrbStack Helper	/Applications/OrbStack.app/Contents/Frameworks/OrbStack Helper.app/Contents/MacOS/OrbStack Helper vmgr -build-id macho:f05617e057d83e1c951ceb158b6406f3 -handoff
udp	127.139.177.194	53	50097	1	0	mullvad-daemon	/Applications/Mullvad VPN.app/Contents/Resources/mullvad-daemon -vv
udp	0.0.0.0	88	413	1	0	kdc	/System/Library/PrivateFrameworks/Heimdal.framework/Helpers/kdc
udp	::	88	413	1	0	kdc	/System/Library/PrivateFrameworks/Heimdal.framework/Helpers/kdc
udp	0.0.0.0	137	1	0	0	launchd	/sbin/launchd
udp	0.0.0.0	137	9200	1	222	netbiosd	/usr/sbin/netbiosd
udp	0.0.0.0	138	1	0	0	launchd	/sbin/launchd
udp	0.0.0.0	138	9200	1	222	netbiosd	/usr/sbin/netbiosd
udp	::	547	71057	1	4294967294	dhcp6d	/usr/libexec/dhcp6d
udp	0.0.0.0	3722	77530	1	501	rapportd	/usr/libexec/rapportd
udp	::	3722	13701	1	501	remotepairingd	/Library/Apple/System/Library/PrivateFrameworks/RemotePairing.framework/Versions/A/XPCServices/remotepairingd.xpc/Contents/MacOS/remotepairingd
udp	::	3722	77530	1	501	rapportd	/usr/libexec/rapportd
udp	0.0.0.0	5353	478	1	65	mDNSResponder	/usr/sbin/mDNSResponder
udp	0.0.0.0	5353	61161	61154	501	Brave Browser Helper (Aperitif)	/Applications/Brave Browser.app/Contents/Frameworks/Brave Browser Framework.framework/Versions/159.1.101.63/Helpers/Brave Browser Helper (Aperitif).app/Contents/MacOS/Brave Browser Helper (Aperitif) --type=utility --utility-sub-type=network.mojom.NetworkService --lang=en-US --service-sandbox-type=network --metrics-client-id=e980f2c1-c12d-4973-9fc4-0c82c3857deb --start-stack-profiler --shared-files --metrics-shmem-handle=1752395122,r,10820737156219811106,6022822186170247423,524288 --field-trial-handle=171837
udp	::	5353	478	1	65	mDNSResponder	/usr/sbin/mDNSResponder
udp	::	5353	61161	61154	501	Brave Browser Helper (Aperitif)	/Applications/Brave Browser.app/Contents/Frameworks/Brave Browser Framework.framework/Versions/159.1.101.63/Helpers/Brave Browser Helper (Aperitif).app/Contents/MacOS/Brave Browser Helper (Aperitif) --type=utility --utility-sub-type=network.mojom.NetworkService --lang=en-US --service-sandbox-type=network --metrics-client-id=e980f2c1-c12d-4973-9fc4-0c82c3857deb --start-stack-profiler --shared-files --metrics-shmem-handle=1752395122,r,10820737156219811106,6022822186170247423,524288 --field-trial-handle=171837
udp	0.0.0.0	41641	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
udp	::	41641	84874	1	0	io.tailscale.ipn.macsys.network	/Library/SystemExtensions/6CFE9A61-D63C-4765-A913-31E383A0C27F/io.tailscale.ipn.macsys.network-extension.systemextension/Contents/MacOS/io.tailscale.ipn.macsys.network-extension
udp	::	49887	77884	1	501	rex	/Users/mac/Library/Application Support/com.superlogical.rex/RexServer/Versions/Current/Rex Server.app/Contents/MacOS/rex server run --listen unix:///Users/mac/Library/Application%20Support/rex/server.sock --websocket-origin-pattern https://rex.superlogical.com --log-max-size 50MiB --max-sessions 64 --max-blocks 1024 --max-windows 64 --max-panes 64 --log-format text
udp	0.0.0.0	52270	79737	1	501	WeatherWidget	/System/Applications/Weather.app/Contents/PlugIns/WeatherWidget.appex/Contents/MacOS/WeatherWidget -BSServiceDomains {"XPCService":{"Services":{"MainService":{}}}} -LaunchArguments eyJzZXJ2aWNlTmFtZSI6ImNvbS5hcHBsZS53ZWF0aGVyLndpZGdldCIsInR5cGUiOjEsImVuaGFuY2VkU2VjdXJpdHkiOmZhbHNlfQ==
udp	::	54692	77598	1	501	homed	/System/Library/PrivateFrameworks/HomeKitDaemon.framework/Support/homed
udp	::	56070	77543	1	501	replicatord	/System/Library/PrivateFrameworks/ReplicatorCore.framework/Support/replicatord
udp	0.0.0.0	57509	77884	1	501	rex	/Users/mac/Library/Application Support/com.superlogical.rex/RexServer/Versions/Current/Rex Server.app/Contents/MacOS/rex server run --listen unix:///Users/mac/Library/Application%20Support/rex/server.sock --websocket-origin-pattern https://rex.superlogical.com --log-max-size 50MiB --max-sessions 64 --max-blocks 1024 --max-windows 64 --max-panes 64 --log-format text
udp	::	57715	77501	1	501	sharingd	/usr/libexec/sharingd
udp	0.0.0.0	59878	77598	1	501	homed	/System/Library/PrivateFrameworks/HomeKitDaemon.framework/Support/homed
udp	0.0.0.0	60300	74011	1	501	sheprd-remote-control	/Users/mac/Library/Caches/mbx/targets/v1/3f240a84334c34926de9366d3e5988b3117aadb35133fd2aa73de350920fecef/debug/Sheprd.app/Contents/MacOS/sheprd-remote-control serve --state-dir /Users/mac/.local/state/herdr/gpui/remote --port 7443 --bind all --privacy excerpt --device-idle-days 30 --relay https://sfo3.relay.sheprd.org --relay-pin CwavFJ088phCb422oqSczCoLrBYTe4rOm1L5pvaSmj4 --herdr-socket /Users/mac/.config/herdr/herdr-client.sock --chat-dir /Users/mac/.local/state/herdr/acp --core-socket /Users/mac/.local/
"#;

pub const GPU_PORTS: &str = r#"t=1797131828
complete=0
unreadable=364
source=procfs

tcp	0.0.0.0	22	-	-	0	-	-
tcp	::	22	-	-	0	-	-
tcp	127.0.0.53	53	-	-	974	-	-
tcp	127.0.0.54	53	-	-	974	-	-
tcp	172.17.0.1	53	-	-	974	-	-
tcp	127.0.0.1	631	-	-	0	-	-
tcp	::1	631	-	-	0	-	-
tcp	::	7443	4113604	4113583	1000	sheprd-remote-c	/usr/bin/sheprd-remote-control serve --state-dir /home/mac/.local/state/herdr/gpui/remote --port 7443 --bind all --privacy excerpt --device-idle-days 30 --herdr-socket /home/mac/.config/herdr/herdr-client.sock --chat-dir /home/mac/.local/state/herdr/acp --core-socket /run/user/1000/herdr-core/default.sock --core-session default
tcp	100.86.204.19	7777	1078135	4113583	1000	bedside	/home/mac/.local/bin/bedside daemon
tcp	127.0.0.1	8189	1499683	4113583	1000	python	/home/mac/.local/share/primed/current/.venv-server/bin/python -m primed --forwarded-port 8189 --allowed-origin http://lin-big-omarchy.tail0000.ts.net:8190 --allowed-origin http://lin-big-omarchy:8190 --allowed-origin http://lin-big-omarchy.local:8190 --allowed-origin http://100.86.204.19:8190 --allowed-origin http://[fd7a:115c:a1e0::5731:cc14]:8190 --allowed-origin http://192.168.1.219:8190 --allowed-origin https://lin-big-omarchy.tail0000.ts.net:8443
tcp	100.86.204.19	8190	-	-	0	-	-
tcp	127.0.0.1	8190	1499683	4113583	1000	python	/home/mac/.local/share/primed/current/.venv-server/bin/python -m primed --forwarded-port 8189 --allowed-origin http://lin-big-omarchy.tail0000.ts.net:8190 --allowed-origin http://lin-big-omarchy:8190 --allowed-origin http://lin-big-omarchy.local:8190 --allowed-origin http://100.86.204.19:8190 --allowed-origin http://[fd7a:115c:a1e0::5731:cc14]:8190 --allowed-origin http://192.168.1.219:8190 --allowed-origin https://lin-big-omarchy.tail0000.ts.net:8443
tcp	192.168.1.219	8190	1499687	4113583	1000	socat	/usr/bin/socat TCP-LISTEN:8190,bind=192.168.1.219,fork,reuseaddr TCP:127.0.0.1:8189
tcp	fd7a:115c:a1e0::5731:cc14	8190	-	-	0	-	-
tcp	100.86.204.19	8191	-	-	0	-	-
tcp	127.0.0.1	8191	4113608	4113583	1000	python3	/usr/bin/python3 /home/mac/src/primed-studio/.agent-state/reviews/server.py
tcp	fd7a:115c:a1e0::5731:cc14	8191	-	-	0	-	-
tcp	127.0.0.1	8316	2156750	2156708	1000	python	/home/mac/src/primed-worktrees/perf-stalls-13/.venv-server/bin/python /home/mac/src/primed-worktrees/perf-stalls-13/.scratch/perf/server.py .scratch/perf/home100k 100000 8316
tcp	100.86.204.19	8443	-	-	0	-	-
tcp	fd7a:115c:a1e0::5731:cc14	8443	-	-	0	-	-
tcp	100.86.204.19	8445	-	-	0	-	-
tcp	fd7a:115c:a1e0::5731:cc14	8445	-	-	0	-	-
tcp	127.0.0.1	33155	2167085	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-visibility.py --synthetic --port 33155
tcp	::1	33385	2167075	2166714	1000	node-MainThread	node /home/mac/src/primed-worktrees/acc-1212-p/tests/browser/chromium_server.js
tcp	::1	33529	2167065	2166714	1000	node-MainThread	node /home/mac/src/primed-worktrees/acc-1212-p/tests/browser/chromium_server.js
tcp	127.0.0.1	34505	2195279	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-visibility.py --synthetic --port 34505
tcp	127.0.0.1	37409	4117416	4113818	1000	claude	/home/mac/.local/share/mise/installs/claude/latest/claude --dangerously-skip-permissions
tcp	127.0.0.1	37491	2204054	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-gallery.py --count 60 --port 37491
tcp	::1	37625	2167103	2166714	1000	node-MainThread	node /home/mac/src/primed-worktrees/acc-1212-p/tests/browser/chromium_server.js
tcp	127.0.0.1	39415	2204235	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-visibility.py --synthetic --port 39415
tcp	fd7a:115c:a1e0::5731:cc14	39562	-	-	0	-	-
tcp	::1	42157	2167083	2166714	1000	node-MainThread	node /home/mac/src/primed-worktrees/acc-1212-p/tests/browser/chromium_server.js
tcp	::1	42235	2167055	2166714	1000	node-MainThread	node /home/mac/src/primed-worktrees/acc-1212-p/tests/browser/chromium_server.js
tcp	127.0.0.1	43277	4117951	4113817	1000	claude	/home/mac/.local/share/mise/installs/claude/latest/claude --dangerously-skip-permissions
tcp	::1	44903	2167115	2166714	1000	node-MainThread	node /home/mac/src/primed-worktrees/acc-1212-p/tests/browser/chromium_server.js
tcp	127.0.0.1	46587	-	-	0	-	-
tcp	127.0.0.1	49309	2203765	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-visibility.py --synthetic --port 49309
tcp	::1	49777	1820866	1	1000	bedside	/home/mac/scratch/bedside-pr180/target/release/bedside daemon --config /home/mac/scratch/bedside-bench/config.toml --data /home/mac/scratch/bedside-bench/data --socket /home/mac/scratch/bedside-bench/sock
tcp	127.0.0.1	53687	2205120	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-visibility.py --synthetic --port 53687
tcp	100.86.204.19	53900	-	-	0	-	-
tcp	127.0.0.1	55615	2196008	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-visibility.py --synthetic --port 55615
tcp	127.0.0.1	57285	2200314	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-gallery.py --count 60 --port 57285
tcp	127.0.0.1	57353	2207154	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-layout.py --synthetic --port 57353
tcp	127.0.0.1	59807	2191905	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-guides.py --directory /home/mac/src/primed-worktrees/acc-1212-p/results/browser-all/20261212-191024-1587927-bcfb/worker-2/guide_forms/fixture-dir --port 59807
tcp	127.0.0.1	60247	1817489	1	1000	bedside	/home/mac/scratch/bedside-pr180/target/release/bedside daemon --config /home/mac/scratch/bedside-bench/config.toml --data /home/mac/scratch/bedside-bench/data --socket /home/mac/scratch/bedside-bench/sock
tcp	127.0.0.1	60361	2195861	2166714	1000	python	/home/mac/src/primed-worktrees/acc-1212-p/.venv-server/bin/python /home/mac/src/primed-worktrees/acc-1212-p/services/fixtures/fixture-gallery.py --count 60 --port 60361
udp	127.0.0.53	53	-	-	974	-	-
udp	127.0.0.54	53	-	-	974	-	-
udp	172.17.0.1	53	-	-	974	-	-
udp	0.0.0.0	5353	-	-	967	-	-
udp	0.0.0.0	5353	4113604	4113583	1000	sheprd-remote-c	/usr/bin/sheprd-remote-control serve --state-dir /home/mac/.local/state/herdr/gpui/remote --port 7443 --bind all --privacy excerpt --device-idle-days 30 --herdr-socket /home/mac/.config/herdr/herdr-client.sock --chat-dir /home/mac/.local/state/herdr/acp --core-socket /run/user/1000/herdr-core/default.sock --core-session default
udp	::	5353	-	-	967	-	-
udp	::	5353	4113604	4113583	1000	sheprd-remote-c	/usr/bin/sheprd-remote-control serve --state-dir /home/mac/.local/state/herdr/gpui/remote --port 7443 --bind all --privacy excerpt --device-idle-days 30 --herdr-socket /home/mac/.config/herdr/herdr-client.sock --chat-dir /home/mac/.local/state/herdr/acp --core-socket /run/user/1000/herdr-core/default.sock --core-session default
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	40859	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	0.0.0.0	41641	-	-	0	-	-
udp	::	41641	-	-	0	-	-
udp	0.0.0.0	49145	4113604	4113583	1000	sheprd-remote-c	/usr/bin/sheprd-remote-control serve --state-dir /home/mac/.local/state/herdr/gpui/remote --port 7443 --bind all --privacy excerpt --device-idle-days 30 --herdr-socket /home/mac/.config/herdr/herdr-client.sock --chat-dir /home/mac/.local/state/herdr/acp --core-socket /run/user/1000/herdr-core/default.sock --core-session default
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
udp	::	52968	4113614	4113583	1000	rex	/home/mac/.local/bin/rex server run --log-format text --tailscale --tailscale-hostname lin-big-omarchy-rex
"#;

/// `j` on the Mac: one finished job (a process tree: no pressure, no VRAM).
/// A clock just after the captures, for answers merged in tests (jobs
/// that ended over 24 h before "now" are dropped).
pub const NOW: i64 = 1_797_131_800;

pub const MAC_JOBS: &str = r#"{"live":[],"done":[{"v":1,"lease":"L1148","unit":"pid-39229","label":"agent-coord go test","as":"locks","repo":"agent-coord","locks":"","start":1797131605,"wall":55,"res_cores":4.0,"res_mem":4294967296,"cpu_user_s":24.4,"cpu_sys_s":16.2,"cpu_seen_s":40.3,"cores_avg":0.74,"cores_p95":2.0,"cores_max":3.0,"mem_peak":498618088,"mem_avg":87881876,"io_r":9506816,"io_w":487198720,"psi_cpu_s":null,"psi_mem_s":null,"psi_io_s":null,"vram_peak":null,"sm_avg":0.0,"gpu_active_s":0,"e_cpu_wh":0.02,"e_gpu_wh":0.0,"e_wh":0.02,"end":1797131660}],"agent_coord":true}"#;

/// `k L1148` on the Mac.
pub const MAC_K_L1148: &str = r#"1797131606 2 150 job
cpu 100 -,208,46,115,102,101,107,100,106,59,23,62,93,182,300,63,54,47,54,28,64,90,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
cpu.sys 100 -,21,30,85,76,74,80,74,78,38,15,49,54,2,1,1,1,1,1,12,43,60,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
mem 1 27,41,44,79,78,78,78,78,48,52,56,47,475,85,86,88,90,91,80,47,74,11,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
io.r 1 -,4000,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,330,16,0,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
io.w 1 -,7700,3200,22000,34000,30000,39000,33000,30000,1900,0,14000,22000,0,0,0,0,0,0,210,0,0,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
w 10 -,2,6,21,26,25,27,25,26,9,0,12,26,37,62,13,11,9,10,1,18,0,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-"#;

/// `j` on gpu-box: a running job and two finished ones, one on the GPU.
pub const GPU_JOBS: &str = r#"{"live":[{"v":1,"lease":"L51563","unit":"agent-coord-L51563-2166640.scope","label":"gate browser","as":"acc-1212-p","repo":"primed-studio","locks":"","start":1797131424,"wall":336,"res_cores":4.0,"res_mem":8589934592,"cpu_user_s":1074.6,"cpu_sys_s":199.8,"cpu_seen_s":1269.5,"cores_avg":3.79,"cores_p95":4.0,"cores_max":4.02,"mem_peak":6656499712,"mem_avg":5462561209,"io_r":0,"io_w":0,"psi_cpu_s":194.7,"psi_mem_s":0.2,"psi_io_s":3.1,"vram_peak":0,"sm_avg":0.0,"gpu_active_s":0,"e_cpu_wh":2.393,"e_gpu_wh":0.0,"e_wh":2.393,"agent_kind":"claude","agent_session":"d3f0fba7-1598-4857-bece-a0f8bd0c9201","now":{"cpu":3.99,"cpu.sys":0.77,"mem":5144,"psi.cpu":52,"psi.mem":0,"psi.io":1,"w":29.1},"spark":[4.0,4.0,4.0,4.0,3.99,4.0,3.99,4.0,4.0,4.0,3.99,4.0,3.99,3.78,3.5,3.36,3.48,3.23,3.68,3.69,3.49,3.22,3.63,3.59,3.58,3.3,3.14,3.53,3.72,3.47,3.75,3.93,3.96,4.0,4.0,4.01,3.98,4.01,3.99,4.0,3.99,3.99,4.01,4.0,4.0,4.0,3.98,4.02,4.0,4.0,3.99,4.0,4.0,4.0,4.0,3.99,3.99,4.0,4.01,3.99]}],"done":[{"v":1,"lease":"L51520","unit":"agent-coord-L51520-1964692.scope","label":"gate test","as":"perf-queue-13","repo":"primed-studio","locks":"","start":1797130510,"wall":566,"res_cores":2.0,"res_mem":9663676416,"cpu_user_s":1020.2,"cpu_sys_s":175.1,"cpu_seen_s":1193.9,"cores_avg":2.11,"cores_p95":3.75,"cores_max":4.06,"mem_peak":2645958656,"mem_avg":1288651846,"io_r":0,"io_w":0,"psi_cpu_s":34.8,"psi_mem_s":1.7,"psi_io_s":1.8,"vram_peak":0,"sm_avg":0.0,"gpu_active_s":0,"e_cpu_wh":2.647,"e_gpu_wh":0.0,"e_wh":2.647,"end":1797131076},{"v":1,"lease":"L51544","unit":"lab-train-eval-moss-1797131220.service","label":"train-eval moss","as":"lab","repo":"lab","locks":"","start":1797131188,"wall":332,"res_cores":1.0,"res_mem":11811160064,"cpu_user_s":269.5,"cpu_sys_s":53.3,"cpu_seen_s":263.4,"cores_avg":0.97,"cores_p95":1.0,"cores_max":1.07,"mem_peak":26661195776,"mem_avg":18214771613,"io_r":0,"io_w":0,"psi_cpu_s":2.4,"psi_mem_s":0.0,"psi_io_s":3.3,"vram_peak":24274534400,"sm_avg":79.9,"gpu_active_s":266,"e_cpu_wh":0.723,"e_gpu_wh":21.54,"e_wh":22.263,"end":1797131520}],"agent_coord":true}"#;

/// `k L51563` on gpu-box: the running job (asked a little after the `j`).
pub const GPU_K_L51563: &str = r#"1797131424 2 182 job
cpu 100 -,-,320,400,400,399,401,400,398,387,400,398,400,401,400,397,402,389,402,399,401,400,398,402,400,400,400,399,401,400,399,400,398,401,401,400,400,399,400,401,400,400,398,-,392,386,316,330,376,381,341,383,378,389,362,381,378,346,386,356,368,371,366,330,369,372,364,343,359,357,345,373,344,360,355,359,349,355,332,328,342,363,338,372,368,353,308,360,334,376,362,363,340,341,349,349,378,395,390,348,400,400,399,401,400,400,401,397,402,400,400,400,400,399,400,399,400,400,400,399,400,399,378,350,336,348,323,368,369,349,322,363,359,358,330,314,353,372,347,375,393,396,400,400,401,398,401,399,400,399,399,401,400,400,400,398,402,400,400,399,400,400,400,400,399,399,400,401,399,400,400,400,400,400,399,400,398,401,401,400,400,-
cpu.sys 100 -,-,46,81,60,93,105,87,111,105,70,84,66,64,73,77,72,56,77,83,75,68,79,76,62,75,56,62,72,52,61,68,63,61,67,74,75,67,72,66,67,64,81,-,62,59,53,52,54,63,65,65,47,48,51,52,53,54,50,50,58,59,56,45,59,63,50,58,62,59,51,57,56,59,64,51,41,54,54,59,53,56,60,64,61,53,36,53,55,56,63,60,63,59,49,42,54,56,66,71,70,60,51,48,48,64,57,56,58,51,57,55,43,39,47,63,45,46,46,45,58,60,39,43,41,39,36,47,53,43,36,36,41,51,43,38,40,39,45,34,50,50,58,55,48,53,48,61,61,48,52,53,54,75,105,103,92,61,22,73,63,69,77,68,85,69,81,84,77,81,73,68,67,79,89,75,71,64,72,67,56,-
mem 1 -,431,824,2001,2729,3251,3681,3975,4132,4257,4393,4544,4878,5083,4720,4561,4621,4855,5007,5021,5089,5201,5063,5014,5138,5102,5242,5123,5134,5269,5253,5196,5329,5587,5401,5268,5376,5314,5380,5406,5522,5668,5467,-,5575,5517,5574,5499,5718,5668,5521,5522,5680,5660,5791,5695,5595,5746,5791,5650,5412,5363,5384,5407,5271,5378,5477,5468,5698,5844,6221,5954,5793,5788,5714,5816,5928,5880,5743,5838,5545,5625,5822,5939,5998,5405,5223,5387,5480,5639,5842,5757,5917,6111,6096,6178,5499,5534,5362,5464,5363,5540,5664,5778,5988,6069,4694,4864,4932,5038,5065,5079,5146,5198,5206,5122,5175,5214,5243,5174,4946,5075,5013,5103,5145,5189,4887,4843,4934,5012,5087,5077,5145,5098,5027,5103,5178,5257,5197,5271,5222,5301,5190,5245,5243,5177,4721,4817,4925,5078,5128,5257,5083,4750,5025,5033,5177,5370,5421,5357,5460,5346,5419,5489,5533,5672,5292,4985,5144,5274,5140,5327,5096,5164,5284,5330,5413,5507,5460,5690,5732,-
psi.cpu 1 -,-,27,69,77,64,67,60,59,51,55,54,53,54,53,55,58,54,53,59,54,61,56,53,44,52,53,51,61,53,51,56,54,52,56,55,51,57,59,54,56,48,52,-,54,59,60,59,58,59,60,71,59,53,56,55,52,54,56,52,50,58,60,60,59,65,64,59,65,65,62,59,59,68,61,65,55,53,57,61,56,61,63,62,60,57,53,58,56,58,66,67,63,62,59,62,57,67,64,60,51,62,49,50,45,46,56,68,68,66,70,61,67,68,70,69,72,67,69,66,67,61,59,55,60,61,64,66,61,63,56,53,65,58,64,56,55,58,61,60,57,49,50,47,59,57,54,62,67,63,63,58,47,59,51,56,52,55,69,56,56,59,58,54,59,46,60,60,52,52,52,49,56,57,55,56,57,52,59,59,47,-
psi.mem 1 -,-,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,-,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,4,3,1,0,0,0,0,0,0,0,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,-
psi.io 1 -,-,3,1,1,2,1,0,0,0,0,1,0,0,0,1,0,0,1,1,2,1,1,1,1,1,1,1,1,1,2,1,1,1,1,1,1,1,2,3,2,2,1,-,1,1,1,1,1,2,1,1,1,2,1,1,1,1,1,1,1,1,1,1,1,1,2,2,1,1,0,1,1,1,1,1,1,2,1,1,1,1,1,1,1,0,1,0,1,2,1,1,0,0,0,0,0,1,1,2,2,1,1,1,1,2,1,1,1,1,0,0,0,0,1,1,0,0,1,0,1,1,1,1,1,1,0,1,1,1,0,0,0,1,0,0,0,0,1,0,1,0,1,0,0,0,0,1,1,1,0,1,1,1,1,1,1,1,1,2,2,2,1,2,1,1,1,1,1,1,1,1,0,0,1,1,1,1,1,1,2,-
w 10 -,0,279,284,289,286,288,286,289,270,287,287,281,279,288,280,262,258,270,268,273,294,289,281,284,282,282,278,281,284,282,283,280,285,284,289,288,284,290,288,286,283,278,-,528,248,199,209,238,244,213,243,238,247,231,240,240,220,246,229,236,236,232,209,233,237,229,217,227,226,218,236,218,227,225,227,221,224,210,207,217,230,213,235,233,223,195,228,212,237,229,229,216,216,220,221,239,249,248,221,287,284,282,285,281,291,284,284,282,286,282,288,285,286,287,292,287,280,282,283,270,263,240,222,215,219,204,233,234,223,204,230,225,227,209,199,224,236,220,239,254,266,287,285,290,291,284,281,284,290,290,288,288,290,289,279,288,287,292,291,291,283,283,287,291,278,284,286,291,285,277,290,285,288,292,295,309,279,349,429,439,-"#;

/// `k L51520` on gpu-box: a finished job with CPU pressure.
pub const GPU_K_L51520: &str = r#"1797130512 2 300 job
cpu 100 -,119,98,98,99,100,101,114,130,114,103,99,100,100,100,99,100,106,109,193,196,169,184,195,197,190,196,197,198,197,194,197,191,177,154,110,191,120,185,174,197,158,136,117,121,169,198,197,197,190,194,191,196,197,197,194,179,141,156,156,124,59,166,121,168,193,181,173,167,170,192,137,193,194,190,177,177,170,186,192,197,195,196,197,171,192,199,199,199,199,199,197,199,199,199,198,199,199,199,199,197,186,199,200,199,198,200,194,200,201,197,196,200,194,168,173,193,199,199,200,199,199,201,199,201,197,202,186,160,176,249,402,401,398,357,236,322,314,338,288,289,325,279,357,373,400,385,315,288,406,394,389,356,287,303,299,268,272,201,194,246,293,274,281,279,337,298,218,220,217,222,293,372,389,390,386,378,298,262,376,401,324,336,238,273,265,291,306,330,237,345,234,366,318,204,213,324,249,217,267,299,356,395,304,213,222,238,188,222,269,369,266,189,266,267,186,157,179,190,180,180,205,149,138,112,145,172,162,184,161,164,215,204,166,147,163,157,184,220,204,225,182,195,241,238,257,230,249,245,239,215,257,241,279,286,283,288,281,294,375,392,360,295,288,290,295,290,269,15,0,3,5,0,0,2,0,5,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
cpu.sys 100 -,22,3,3,2,1,2,13,12,17,10,2,5,0,0,0,3,3,6,32,18,3,6,9,7,4,9,18,17,34,56,63,60,61,40,15,16,74,84,69,71,50,33,31,27,11,6,2,5,23,13,19,12,11,2,3,3,20,17,28,62,27,26,2,12,6,23,37,13,15,19,5,6,34,34,14,9,6,9,4,2,6,2,2,11,38,3,8,3,10,3,3,5,12,12,40,6,59,50,40,30,79,75,53,31,28,22,31,34,39,22,33,46,49,41,40,25,6,24,33,37,33,10,24,32,25,14,12,40,37,63,75,69,67,92,71,102,84,94,58,56,45,34,40,60,46,52,38,39,63,67,59,55,69,72,72,54,69,82,78,66,83,81,84,80,104,62,57,48,13,23,28,49,18,30,23,29,75,101,107,98,98,133,68,73,71,58,60,59,51,77,37,69,63,7,27,42,24,37,35,36,71,63,54,43,41,38,31,19,23,44,35,31,40,63,29,17,25,28,35,24,22,9,9,10,8,27,21,23,36,31,27,14,10,17,22,34,29,23,21,22,18,22,27,16,15,17,23,26,28,13,21,17,15,18,21,11,14,14,10,3,7,6,4,3,3,3,13,5,0,1,2,0,0,1,0,1,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
mem 1 206,112,152,211,215,217,220,81,81,91,215,152,173,175,175,176,82,111,63,601,714,732,752,771,796,803,872,1257,997,1024,977,870,875,986,880,833,1115,1562,1966,2111,2446,985,1017,1020,980,1222,981,970,953,957,1155,1044,1058,1103,1109,1061,1070,1261,1401,1099,1095,1099,1087,1091,1273,1384,1203,1205,1339,1257,1229,1214,1217,1250,1240,1238,1253,1251,1259,1284,1280,1286,1274,1273,73,365,460,539,542,563,564,573,606,703,725,810,782,767,765,781,786,824,832,725,721,738,1018,859,1113,1102,1118,850,932,908,1021,980,892,1055,1012,1043,1044,1448,1466,1200,1458,1394,1609,1093,935,1022,1428,1822,2198,1951,1366,1041,1087,1206,1084,1106,1144,954,1093,1125,1510,1959,1057,1084,1182,1693,1933,1937,1378,1338,1338,1359,1387,1070,1157,1073,1133,1201,1186,1211,1267,1524,1334,1609,1487,1226,1387,1357,1411,1510,1581,1559,1598,1354,1596,2234,2277,1268,1314,1299,1315,1308,1911,1714,1951,1358,1387,1490,1600,1442,1425,1439,1459,1457,1505,1563,1628,2057,2390,1489,1506,1509,1580,1608,1627,1724,2324,1539,1540,1541,1669,1651,1731,1656,1734,1706,1663,1633,1606,1611,1622,1681,1730,1903,1631,1633,1641,1685,1679,1695,1696,1713,1713,1761,1718,1727,1778,1750,1754,1792,1788,1799,1829,1943,1854,1933,1865,1881,1880,1925,1982,1943,1950,1957,1974,1983,1981,1982,1997,1986,1989,1990,1989,266,295,295,297,296,296,296,296,295,238,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
psi.cpu 1 -,12,3,3,2,1,1,4,4,4,1,0,3,1,1,1,1,2,1,0,1,0,0,0,0,1,0,0,0,3,9,10,5,8,5,2,1,3,2,4,3,5,3,3,2,1,2,0,1,1,2,1,1,0,0,1,1,2,2,3,2,1,1,0,1,1,4,3,2,1,1,1,1,4,6,5,3,1,2,1,1,0,0,0,1,0,0,2,0,1,0,1,0,1,0,1,0,1,2,1,1,2,1,2,28,21,19,10,17,16,14,10,16,13,5,5,2,0,0,3,3,13,15,10,9,10,13,8,1,7,20,13,26,23,2,0,2,2,5,2,0,5,1,1,7,26,11,2,1,11,13,12,8,1,1,1,1,0,1,2,1,2,2,1,1,2,1,0,1,0,2,1,2,1,2,7,6,2,2,9,14,9,5,1,0,1,8,5,6,2,1,0,7,3,0,0,2,1,1,0,1,7,30,16,22,20,27,30,11,10,38,8,14,26,19,27,44,28,29,28,27,20,20,27,30,9,18,27,14,18,20,14,14,19,22,22,25,22,10,7,22,18,14,10,7,7,10,6,7,8,7,6,6,3,2,0,0,0,0,0,0,1,0,1,1,0,2,6,0,0,0,0,0,0,0,0,0,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
psi.mem 1 -,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,25,17,20,19,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
psi.io 1 -,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,1,0,0,0,0,0,1,1,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,0,2,0,0,0,0,0,1,4,3,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,3,5,3,2,2,0,2,3,3,3,4,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,2,3,2,2,2,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,3,3,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,1,0,0,3,2,2,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,1,1,0,1,0,0,0,1,0,0,1,0,0,0,0,0,0,0,0,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
w 10 0,79,64,64,65,66,71,77,91,78,73,70,68,66,66,67,68,75,81,159,145,122,131,141,151,145,146,134,141,138,137,142,137,125,110,79,130,84,122,116,134,114,96,82,89,120,141,138,138,143,133,147,143,162,156,136,131,100,106,111,87,46,122,92,116,125,121,115,113,121,143,96,129,138,145,119,120,117,124,131,136,146,154,186,137,171,169,152,163,169,165,160,171,165,169,160,186,187,182,178,178,158,165,169,187,163,168,161,168,170,157,158,163,170,163,154,177,172,176,175,170,171,172,175,172,161,176,161,141,154,218,307,299,306,287,212,262,259,245,221,275,343,310,315,317,343,330,275,275,325,331,323,326,277,289,277,262,271,222,213,249,286,248,272,273,307,276,238,218,205,204,251,293,306,304,308,301,245,232,299,309,273,274,218,243,221,251,259,270,224,291,236,295,275,212,224,296,240,218,258,263,301,278,204,136,140,151,118,142,170,232,170,121,170,170,120,98,113,120,115,113,130,95,87,73,91,109,102,117,103,103,137,130,105,93,103,100,117,141,129,146,117,124,156,158,168,149,163,162,158,144,169,157,181,219,301,308,296,308,351,346,335,274,215,225,246,235,208,17,0,4,8,0,0,3,0,8,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-"#;

/// `k L51544` on gpu-box: a finished job on the GPU.
pub const GPU_K_L51544: &str = r#"1797131240 2 150 job
cpu 100 -,100,101,101,100,101,101,100,101,96,98,94,100,99,101,100,101,101,99,100,100,99,101,104,99,98,99,101,99,98,107,100,101,99,101,99,101,101,100,101,99,100,101,99,101,100,101,101,99,101,101,99,100,99,100,100,99,101,99,101,101,99,100,98,101,100,99,101,101,100,101,100,101,101,99,100,100,100,100,99,101,101,99,101,101,99,101,99,101,101,99,101,101,98,99,93,92,95,93,95,93,91,92,95,93,94,96,91,91,88,92,96,93,95,89,94,97,96,96,93,96,96,94,95,95,95,96,93,97,95,97,96,97,96,96,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
cpu.sys 100 -,1,0,0,1,1,0,1,0,0,0,0,1,1,0,1,2,0,2,0,0,2,0,3,8,13,9,8,13,5,16,8,6,13,5,8,9,7,11,6,8,9,8,12,6,8,8,9,13,8,7,14,3,11,8,6,13,5,8,9,7,13,6,8,10,9,12,7,9,10,9,13,8,8,15,7,10,9,8,13,10,9,15,6,10,14,7,12,10,10,14,6,10,14,5,9,4,7,6,6,8,5,6,6,6,8,5,5,6,6,11,2,9,5,5,7,7,11,6,6,7,5,12,2,9,4,7,7,6,9,5,8,0,7,26,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
mem 1 17288,17286,17300,17302,17302,17318,17320,17320,17325,17326,17326,17340,17342,17342,17344,17346,17346,17360,17361,17361,17363,17365,17364,17370,17373,17381,17386,17387,17387,17388,17337,17337,17339,17339,17340,17342,17342,17344,17343,17345,17347,17347,17349,17349,17350,17352,17352,17354,17354,17356,17357,17357,17359,17360,17360,17362,17362,17364,17365,17365,17367,17367,17369,17370,17370,17372,17372,17374,17376,17376,17378,17377,17379,17381,17381,17383,17384,17384,17386,17386,17388,17389,17389,17391,17393,17393,17394,17395,17396,17397,17397,17399,17401,17400,17403,17403,17404,17407,17406,17408,17408,17410,17412,17411,17413,17413,17415,17417,17416,17418,17418,17420,17421,17421,17423,17423,17425,17424,17426,17428,17428,17430,17430,17432,17433,17434,17436,17435,17437,17438,17439,17380,17380,16928,16861,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
psi.cpu 1 -,0,0,0,0,0,0,0,0,1,0,2,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,3,3,1,1,1,1,3,2,1,2,1,2,2,2,9,3,1,2,2,4,1,1,0,1,1,1,1,1,1,1,1,1,2,1,1,1,1,1,0,1,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
psi.mem 1 -,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
psi.io 1 -,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
vram 1 -,-,23130,23130,23130,23130,23130,23136,23136,23136,23136,23136,23136,23136,23136,23136,23136,23136,23136,23136,23136,23136,23140,23140,23140,23140,23140,23142,23142,23142,23142,23142,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,23150,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
sm 1 -,-,64,64,64,64,64,87,87,87,87,87,77,77,77,77,77,84,84,84,84,84,87,87,87,87,87,36,36,36,36,36,84,84,84,84,84,83,83,83,83,83,81,81,81,81,81,84,84,84,84,84,81,81,81,81,81,84,84,84,84,84,83,83,83,83,83,84,84,84,84,84,84,84,84,84,84,86,86,86,86,86,87,87,87,87,87,84,84,84,84,84,82,82,82,82,82,78,78,78,78,78,81,81,81,81,81,83,83,83,83,83,82,82,82,82,82,81,81,81,81,81,80,80,80,80,80,80,80,80,80,80,62,62,62,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-
w 10 0,159,3074,2931,3509,2902,3091,3705,2982,2694,3459,2625,3036,3227,2770,3310,3161,2888,3318,3099,2808,3261,3103,2367,1551,1750,2164,2994,3367,2793,3372,2932,2781,3496,2766,3264,3032,2795,3594,2745,3146,3080,2698,3585,2727,3190,3122,2835,3581,2900,2933,3376,2621,3540,2850,2914,3428,2654,3408,2876,2840,3506,2709,3323,3100,2827,3603,2749,3159,3232,2776,3616,2919,3001,3454,2868,3278,3092,2782,3619,3077,3057,3609,2966,3270,3319,2941,3598,3021,3037,3686,2945,3248,3325,2750,3541,2522,3075,3044,2787,3552,2704,3157,3061,2635,3519,2739,3241,2997,2687,3355,2596,3524,2630,3011,3168,2721,3556,2666,3106,2982,2728,3452,2547,3488,2595,3021,3278,2794,3484,2728,2943,1539,1466,1461,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-"#;

/// A `C` answer as the daemon encodes it, from a series text above.
pub fn history(text: &str) -> Vec<u8> {
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split(' ').collect();
    let (start, step, nb): (i64, u32, usize) = (head[0].parse().unwrap(), head[1].parse().unwrap(), head[2].parse().unwrap());
    // the job series (src/jobs.rs, which the `tui`-only build leaves out)
    let names = ["cpu", "cpu.sys", "mem", "io.r", "io.w", "psi.cpu", "psi.mem", "psi.io", "vram", "sm", "w"];
    let scales = [100u32, 100, 1, 1, 1, 1, 1, 1, 1, 1, 10];
    let mut res = crate::proto::query::QueryResult::new(&names, start, start + nb as i64 * step as i64, step, head[3]);
    for (sr, &sc) in res.series.iter_mut().zip(&scales) {
        sr.scale = sc;
    }
    for l in lines {
        let mut f = l.splitn(3, ' ');
        let (name, _scale, vals) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap());
        let si = names.iter().position(|n| *n == name).unwrap();
        let vals = vals.split(',').map(|v| if v == "-" { crate::series::MISSING } else { v.parse().unwrap() });
        res.add_raw_slots(si, start, step, vals, scales[si]);
    }
    let mut b = Vec::new();
    crate::proto::encode_history(&mut b, &res, None).unwrap();
    b.split_off(5)
}

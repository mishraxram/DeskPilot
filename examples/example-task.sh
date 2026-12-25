#!/bin/bash
# Example: Use DeskPilot to create a note

# Start daemon in review mode
./target/release/deskpilotd --mode review --app mousepad --timeout-secs 60 &
DAEMON_PID=$!

# Wait for daemon to start
sleep 2

# Send MCP request to observe mousepad
echo '{"jsonrpc":"2.0","id":1,"method":"observe","params":{"app":"mousepad"}}' | \
  ./target/release/deskpilot mcp

# Wait for user to approve actions
sleep 10

# Stop daemon
kill $DAEMON_PID

echo "Example task complete!"

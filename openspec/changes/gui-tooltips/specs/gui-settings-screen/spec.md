# Spec Delta

## REMOVED Requirements

### Requirement: The Snapcast icon shows a tooltip

**Reason**: Replaced by the unified app-wide tooltip framework and concise one-to-two-word clickable-icon tooltip contract in `gui-tooltips`. The bespoke 300 ms CSS tooltip and multi-clause two-function copy are retired.
**Migration**: The Snapcast icon uses the shared `gui-tooltips` framework with a concise one-to-two-word action tooltip; its left-click and right-click behaviors remain unchanged.

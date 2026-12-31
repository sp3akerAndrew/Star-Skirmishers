// Raise this whenever an older copy of the game can no longer play on the server for another reason than its rules.
// It is part of the version in version.mjs, which changes by itself with the rules.
export const protocol=4
// How many steps past the server's last news a player may send keys for. The server accepts slightly more.
export const maxLead=180
// Thrust, two turns, four weapons, two abilities, jump, the third ability and reverse. Bits in this order in online play.
export const keyCount=12
// The result of a skirmish in which both fleets were lost. The others are the winning side, 0 or 1.
export const tie=2

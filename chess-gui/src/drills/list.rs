//! The endgame drills: what to do, how it works, and where it starts. The player
//! always has White; `drills_tests.rs` checks every position against perfect play.

/// What counts as success.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Give checkmate.
    Mate,
    /// Get a new queen (or rook) that cannot be taken.
    Promote,
    /// Keep Black from winning until the game is drawn.
    Hold,
}

/// One kind of ending to practise.
#[derive(Debug)]
pub struct Drill {
    /// Name in the results file; never change it.
    pub id: &'static str,
    pub title: &'static str,
    pub goal: Goal,
    /// The method, in a few words.
    pub lesson: &'static str,
    /// Said when a pawn move or king move gives the result away.
    pub slip: &'static str,
    /// Piece placement of each start position; White moves first.
    pub starts: &'static [&'static str],
}

/// All drills, easiest first.
pub const DRILLS: [Drill; 7] = [
    Drill {
        id: "queen",
        title: "King and queen: checkmate",
        goal: Goal::Mate,
        lesson: "1. Put the queen a knight's move away from the king; it has to step back.\n\
                 2. Follow it with the queen until it is on the edge.\n\
                 3. Bring your king next to it and give checkmate.\n\
                 Always leave the king one free square until then, or it is stalemate.",
        slip: "",
        starts: &[
            "8/8/2k5/8/8/5K2/8/Q7",
            "8/8/8/3k4/8/8/8/Q3K3",
            "8/8/4k3/8/8/8/8/3QK3",
            "8/3k4/8/8/8/8/8/K6Q",
        ],
    },
    Drill {
        id: "rook",
        title: "King and rook: checkmate",
        goal: Goal::Mate,
        lesson: "1. The rook builds a wall the king cannot cross. Make its room smaller.\n\
                 2. Your king has to help: bring it opposite the other king.\n\
                 3. When the kings face each other, a rook check drives the king back.\n\
                 If nothing works, make a waiting move with the rook along its wall.",
        slip: "",
        starts: &[
            "8/5k2/8/8/8/8/8/1K1R4",
            "8/8/8/4k3/8/8/8/R3K3",
            "8/8/3k4/8/8/8/8/4K2R",
            "8/8/8/3k4/8/8/1R6/K7",
        ],
    },
    Drill {
        id: "race",
        title: "Pawn race: the square",
        goal: Goal::Promote,
        lesson: "Will the king catch your pawn? Draw a square from the pawn to the last row, \
                 as wide as it is high. If the king cannot step into it, the pawn wins the race \
                 alone. A pawn on its first square may jump two, so count from where it lands.",
        slip: "Now the king steps into the pawn's square and catches it.",
        starts: &[
            "8/8/4k3/P7/8/8/8/7K",
            "8/8/8/8/1P4k1/8/8/7K",
            "8/8/3k4/7P/8/8/8/K7",
            "8/8/8/7k/8/8/1P6/7K",
        ],
    },
    Drill {
        id: "escort",
        title: "King in front of the pawn",
        goal: Goal::Promote,
        lesson: "The king goes first, the pawn follows. Walk your king to a square in front of \
                 the pawn, so that it can push the other king away. Do not rush the pawn: \
                 every pawn move you save is a waiting move for later.",
        slip: "Now Black's king gets in front of the pawn and stays there: a draw.",
        starts: &[
            "4k3/8/8/8/4K3/8/4P3/8",
            "8/8/3k4/8/5K2/8/3P4/8",
            "8/8/4k3/8/8/6K1/4P3/8",
            "8/8/k7/8/8/1P1K4/8/8",
        ],
    },
    Drill {
        id: "opposition",
        title: "The opposition",
        goal: Goal::Promote,
        lesson: "When the kings face each other with one square between them, the side that has \
                 to move must give way. That is called having the opposition. Step in front of \
                 the other king, wait for it to go aside, then walk past it on the other side.",
        slip: "Now Black's king can face yours and stop you: a draw.",
        starts: &[
            "3k4/8/4K3/8/2P5/8/8/8",
            "8/5k2/8/4K3/8/5P2/8/8",
            "8/2k5/8/3K4/8/2P5/8/8",
            "8/8/5k2/8/8/5PK1/8/8",
            "8/8/8/4k3/8/3K4/5P2/8",
        ],
    },
    Drill {
        id: "hold",
        title: "Stop the pawn: hold the draw",
        goal: Goal::Hold,
        lesson: "Black wants a new queen; you want a draw. Stay in front of the pawn. When you \
                 must step back, step straight back on the pawn's line. When Black's king comes \
                 forward, step in front of it, with one square between the kings.",
        slip: "Now Black's king can lead the pawn home and get a queen.",
        starts: &[
            "8/8/8/3p4/3k4/8/8/3K4",
            "8/8/8/3p4/4k3/8/8/3K4",
            "8/8/8/8/2k5/3pK3/8/8",
            "8/8/8/2p5/1k6/8/8/1K6",
            "8/8/8/8/6pk/8/5K2/8",
        ],
    },
    Drill {
        id: "corner",
        title: "Pawn on the edge: reach the corner",
        goal: Goal::Hold,
        lesson: "A pawn on the edge of the board does not win if your king reaches the corner \
                 in front of it: nobody can push you out. Head for that corner by the shortest \
                 way, and do not follow the pawn from behind.",
        slip: "Now Black's king can keep you away from the corner.",
        starts: &[
            "8/8/8/2k5/p3K3/8/8/8",
            "8/8/8/7p/6k1/3K4/8/8",
            "8/8/8/8/1k6/p2K4/8/8",
            "8/8/8/5k1p/2K5/8/8/8",
            "8/8/8/pk6/5K2/8/8/8",
        ],
    },
];
